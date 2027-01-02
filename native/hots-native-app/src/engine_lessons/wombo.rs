//! Combos of several heroes that players really do: who takes part, whose turn comes after whose, where it is told of. One plays any hero of it, the
//! others do their parts by habits (play/drill.rs of the engine: `once`, `judge`). The combos themselves stand in wombo.txt beside this file:
//!   [id] title          text, tip, source (an address | what is said there), added (who was added here to make it at least four | why)
//!   life A B C D        the enemies' life in percent, kills A B C D: how many are to fall, by level
//!   foes HERO[:SLOT]..  foes_at X Y, unit KIND X Y (something of the enemies' that stands there), destroy KIND (the task is this, not the enemies),
//!   long SECONDS (for a round)
//!   hero ID TALENTS X Y a member with his talents (TIER:COLUMN, or -) and where he begins, from the middle
//!   beat ID STEPS | words: his next turn. Steps as the habit's, with heroes instead of players: near6@Genji after:Genji.Heroic Heroic@Genji
use super::habit::{Combo, Habit, Moves};
use super::plan::{Act, Plan};
use super::scenario::{Beat, Does, Goal, Scenario, When, VERSION};
use super::trainings;
use crate::egui::{self, Align2, Color32, RichText};
use crate::ui::kit;
use crate::engine_keys;
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::RwLock;

#[derive(Clone, Debug)]
pub struct Member {
    /// As the game's data calls him.
    pub hero: String,
    talents: Vec<String>,
    at: [f32; 2],
}
#[derive(Clone, Debug)]
struct Turn {
    who: usize,
    steps: Vec<String>,
    text: String,
}
#[derive(Clone, Debug, Default)]
pub struct Wombo {
    pub id: String,
    pub title: String,
    pub text: String,
    pub tip: String,
    /// Addresses, and what is said there.
    pub sources: Vec<(String, String)>,
    pub added: Option<String>,
    /// More a joke than a plan for a match.
    pub is_fun: bool,
    pub roster: Vec<Member>,
    turns: Vec<Turn>,
    foes: Vec<(String, Option<String>)>,
    /// Where the enemies stand, how wide.
    foes_at: [f32; 2],
    life: [f32; 4],
    kills: [u8; 4],
    units: Vec<(String, [f32; 2])>,
    destroy: Option<String>,
    long: u32,
}
/// By level: in how many seconds one is to press when it is one's turn, how often the combo is to be done, and over how wide a place the enemies walk.
const WINDOWS: [f32; 4] = [3.5, 2.5, 1.8, 1.3];
const ROUNDS: [i32; 4] = [1, 2, 2, 3];
const PLACE: [f32; 4] = [2.0, 3.0, 4.0, 5.0];
/// So often may it go wrong.
const WRONG: i32 = 3;
/// The first turn comes so many seconds after everybody stands.
const BEGINS: f32 = 2.5;
/// By then who has come anew has his talents (tactics.rs `Step::Stands`: 6 loops after he stands, one a loop); before `BEGINS`.
const READY: f32 = 1.5;
const LONG: u32 = 35;
/// Not a button of his: the right click on what an ally has set up.
const USE: &str = "Use";
fn key(slot: &str) -> String {
    if slot == USE { "ПКМ".into() } else { engine_keys::label(slot) }
}
const FOES: &str = "Muradin Raynor Kaelthas Malfurion Falstad";

static ALL: RwLock<&'static [Wombo]> = RwLock::new(&[]);
pub fn all() -> &'static [Wombo] {
    let known = *ALL.read().unwrap_or_else(|broken| broken.into_inner());
    if known.is_empty() {
        take(include_str!("wombo.txt")).unwrap_or_else(|why| panic!("wombo.txt: {why}")); // it is ours, and a test reads it
        return *ALL.read().unwrap_or_else(|broken| broken.into_inner());
    }
    known
}
/// These instead of those there were; they stay for as long as the client runs.
pub fn take(text: &str) -> Result<(), String> {
    let new: &'static [Wombo] = Box::leak(read(text)?.into_boxed_slice());
    *ALL.write().unwrap_or_else(|broken| broken.into_inner()) = new;
    Ok(())
}
fn read(text: &str) -> Result<Vec<Wombo>, String> {
    let mut all: Vec<Wombo> = Vec::new();
    for (k, whole) in text.lines().enumerate() {
        let whole = whole.trim();
        if whole.is_empty() || whole.starts_with('#') {
            continue;
        }
        let wrong = |why: &str| format!("line {}: {why}: {whole}", k + 1);
        if let Some((id, title)) = whole.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
            let foes = foes_of(FOES);
            all.push(Wombo { id: id.into(), title: title.trim().into(), foes, foes_at: [5.0, 0.0], life: [60.0, 75.0, 90.0, 100.0], kills: [3, 3, 4, 4], long: LONG, ..Wombo::default() });
            continue;
        }
        let (word, rest) = whole.split_once(' ').ok_or_else(|| wrong("no words"))?;
        let rest = rest.trim();
        let one = all.last_mut().ok_or_else(|| wrong("no combo yet"))?;
        let numbers = || rest.split_whitespace().map(|x| x.parse::<f32>()).collect::<Result<Vec<_>, _>>().map_err(|_| wrong("numbers"));
        match word {
            "text" => one.text = rest.into(),
            "tip" => one.tip = rest.into(),
            "added" => one.added = Some(rest.into()),
            "fun" => one.is_fun = rest == "yes",
            "source" => {
                let (address, said) = rest.split_once('|').ok_or_else(|| wrong("address | words"))?;
                one.sources.push((address.trim().into(), said.trim().into()));
            }
            "life" => one.life = numbers()?.try_into().map_err(|_| wrong("four numbers"))?,
            "kills" => one.kills = <[f32; 4]>::try_from(numbers()?).map_err(|_| wrong("four numbers"))?.map(|x| x as u8),
            "foes" => one.foes = foes_of(rest),
            "foes_at" => one.foes_at = numbers()?.try_into().map_err(|_| wrong("two numbers"))?,
            "long" => one.long = rest.parse().map_err(|_| wrong("a number"))?,
            "unit" => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                let [kind, x, y] = words[..] else { return Err(wrong("KIND X Y")) };
                one.units.push((kind.into(), [x.parse().map_err(|_| wrong("X"))?, y.parse().map_err(|_| wrong("Y"))?]));
            }
            "destroy" => one.destroy = Some(rest.into()),
            "hero" => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                let [hero, talents, x, y] = words[..] else { return Err(wrong("ID TALENTS X Y")) };
                let talents = talents.split(',').filter(|talent| *talent != "-").map(String::from).collect();
                one.roster.push(Member { hero: hero.into(), talents, at: [x.parse().map_err(|_| wrong("X"))?, y.parse().map_err(|_| wrong("Y"))?] });
            }
            "beat" => {
                let (who, rest) = rest.split_once(' ').ok_or_else(|| wrong("whose?"))?;
                let (steps, text) = rest.split_once('|').ok_or_else(|| wrong("steps | words"))?;
                let who = one.number(who).ok_or_else(|| wrong("he is not in it"))?;
                let steps: Vec<String> = steps.split_whitespace().map(String::from).collect();
                if steps.iter().any(|step| one.in_players(step, &|k| k as u8 + 1).is_none()) {
                    return Err(wrong("somebody who is not in it"));
                }
                one.turns.push(Turn { who, steps, text: text.trim().into() });
            }
            _ => return Err(wrong("an unknown word")),
        }
    }
    Ok(all)
}
fn foes_of(text: &str) -> Vec<(String, Option<String>)> {
    text.split_whitespace().map(|one| one.split_once(':').map_or((one.into(), None), |(hero, slot)| (hero.into(), Some(slot.into())))).collect()
}
impl Wombo {
    fn number(&self, hero: &str) -> Option<usize> {
        self.roster.iter().position(|member| member.hero == hero)
    }
    /// A step with the players instead of the heroes.
    fn in_players(&self, step: &str, player: &dyn Fn(usize) -> u8) -> Option<String> {
        if let Some((hero, slot)) = step.strip_prefix("after:").and_then(|rest| rest.split_once('.')) {
            return Some(format!("after{}.{slot}", player(self.number(hero)?)));
        }
        let Some((what, of)) = step.split_once('@') else { return Some(step.into()) };
        let is_hero = of.chars().next().is_some_and(char::is_uppercase);
        Some(if is_hero { format!("{what}@{}", player(self.number(of)?)) } else { step.into() })
    }
    pub fn of(id: &str) -> Option<&'static Self> {
        all().iter().find(|one| one.id == id)
    }
    /// What a member does, in words; and all the turns as they come.
    pub fn words_of(&self, who: usize) -> impl Iterator<Item = &str> {
        self.turns.iter().filter(move |turn| turn.who == who).map(|turn| turn.text.as_str())
    }
    pub fn order(&self) -> impl Iterator<Item = (usize, &str)> {
        self.turns.iter().map(|turn| (turn.who, turn.text.as_str()))
    }
    /// Every hero of it has his own results.
    pub fn result_of(&self, hero: &str, level: usize) -> String {
        format!("wombo.{}.{hero}#{level}", self.id)
    }
    pub fn scenario(&self, hero: &str, level: usize) -> Scenario {
        let made = self.without_its_land(hero, level);
        Scenario { land: trainings::land().clone(), ..made }
    }
    pub fn without_its_land(&self, hero: &str, level: usize) -> Scenario {
        let level = level.min(3);
        let you = self.number(hero).unwrap_or(0);
        // the pupil is player 1, the others follow in their order
        let player = |k: usize| if k == you { 1 } else { k as u8 + 1 + u8::from(k < you) };
        let at = |[x, y]: [f32; 2]| trainings::at(x, y);
        let foe_at = |k: usize| at([self.foes_at[0] + [0.0, 1.0, 2.2, 2.0, 1.2][k % 5], self.foes_at[1] + [0.0, 2.0, 0.8, -1.0, -2.2][k % 5]]);
        let mut place = Vec::new();
        let mut stand = |player: u8, hero: &str, at: [f32; 2], talents: &[String]| {
            let all = [
                Command::Look { player, skin: String::new(), mount: String::new() },
                Command::Hero { player, hero: hero.to_owned(), at, level: trainings::HERO_LEVEL, talents: talents.to_vec() },
                Command::Move { unit: 0, at, facing: if player <= 5 { 0.0 } else { 180.0 } },
            ];
            place.extend(all.iter().map(line));
        };
        let mut members: Vec<(u8, usize)> = (0..self.roster.len()).map(|k| (player(k), k)).collect();
        members.sort_unstable();
        for (player, k) in &members {
            let member = &self.roster[*k];
            stand(*player, &member.hero, at(member.at), &member.talents);
        }
        for (k, (foe, _)) in self.foes.iter().enumerate() {
            stand(6 + k as u8, foe, foe_at(k), &[]);
        }

        // ---- what each of them does
        let mut deeds: Vec<Act> = Vec::new();
        let mut act = |does: Does| deeds.push(Act::Do { does });
        // what is left of the round before goes first
        self.units.iter().for_each(|(kind, _)| act(Does::Away { kind: kind.clone() }));
        self.units.iter().for_each(|(kind, to)| act(Does::Units { kind: kind.clone(), player: 12, count: 1, at: at(*to), attack: None, spread: 0.0 }));
        for (player, k) in &members {
            act(Does::Bring { player: *player, to: at(self.roster[*k].at), spread: 0.0 });
        }
        for k in 0..self.foes.len() {
            act(Does::Bring { player: 6 + k as u8, to: foe_at(k), spread: 0.0 });
        }
        if self.life[level] < 100.0 {
            (0..self.foes.len()).for_each(|k| act(Does::Vitals { player: 6 + k as u8, life: self.life[level], energy: 100.0 }));
        }
        let cast = |every: f32, aim: f32, range: f32, steps: Vec<String>| Combo { at: 0, every, aim, range, least: 0.0, steps };
        for (k, (_, slot)) in self.foes.iter().enumerate() {
            let moves = Moves::Box { at: at([self.foes_at[0] + 1.0, self.foes_at[1]]), size: [PLACE[level], PLACE[level]] };
            let combos = slot.iter().map(|slot| cast([8.0, 7.0, 5.0, 4.0][level], [30.0, 50.0, 75.0, 90.0][level], 9.0, vec![slot.clone()])).collect();
            act(Does::Behave { player: 6 + k as u8, habit: Habit { moves, attack: Some(0), combos, ..Habit::default() } });
        }
        let siege = self.destroy.as_ref().and_then(|kind| self.units.iter().find(|unit| unit.0 == *kind)).map(|unit| at(unit.1));
        for (one, k) in &members {
            let steps: Vec<String> = self.turns.iter().filter(|turn| turn.who == *k).flat_map(|turn| &turn.steps).filter_map(|step| self.in_players(step, &player)).collect();
            let mut combos = vec![cast(99.0, 100.0, 200.0, steps)];
            // when it is done everybody fights on as he can
            combos.extend(["Ability1", "Ability2", "Ability3"].map(|slot| cast(4.0, 90.0, 8.0, vec![slot.to_owned()])));
            let habit = Habit { moves: Moves::Chase { of: 0 }, attack: Some(0), once: Some(BEGINS), siege, judge: (*one == 1).then_some(WINDOWS[level]), combos, ..Habit::default() };
            act(Does::Behave { player: *one, habit });
        }

        // ---- round after round
        let mut goals = vec![Goal::Combo { count: 1 }];
        match &self.destroy {
            Some(kind) => goals.push(Goal::Destroy { kind: kind.clone(), players: vec![12, 6, 7, 8, 9, 10] }),
            None => goals.push(Goal::Slay { count: self.kills[level] }),
        }
        let mut plan = Plan::default();
        let start = plan.add([0.0, 0.0], Act::Start);
        let round = plan.then(start, 0, Act::Count { name: "раунд".into(), by: 1 });
        deeds.into_iter().for_each(|deed| drop(plan.then(round, 0, deed)));
        // once more when everybody stands and has his heroic ability: who died keeps the player's own cooldowns (the medivac) and gets his talent some ten loops
        // after he has come, what was held until now cools down from now on (Stukov's arm)
        let stand = plan.then(round, 0, Act::Wait { when: When::Time { seconds: READY } });
        members.iter().for_each(|(player, _)| drop(plan.then(stand, 0, Act::Do { does: Does::Refresh { player: *player } })));
        let task = plan.then(round, 0, Act::Task { title: self.title.clone(), goals, seconds: self.long });
        let well = plan.then(task, 0, Act::Count { name: "сыграно".into(), by: 1 });
        let enough = plan.then(well, 0, Act::Check { name: "сыграно".into(), least: ROUNDS[level] });
        // one looks at it for a moment
        let seen = plan.then(enough, 0, Act::Wait { when: When::Time { seconds: 1.5 } });
        plan.then(seen, 0, Act::Win);
        let rest = plan.then(enough, 1, Act::Wait { when: When::Time { seconds: 3.0 } });
        plan.link(rest, 0, round);
        let badly = plan.then(task, 1, Act::Count { name: "сорвано".into(), by: 1 });
        let again = plan.then(badly, 0, Act::Check { name: "сорвано".into(), least: WRONG });
        plan.then(again, 0, Act::Lose { why: "комбинация сорвалась три раза".into() });
        plan.link(again, 1, rest);
        super::plan_view::lay_out(&mut plan);

        let beats = self.turns.iter().map(|turn| Beat {
            player: player(turn.who),
            slots: turn.steps.iter().filter(|step| *step == "use" || ["Ability", "Heroic", "Trait"].iter().any(|slot| step.starts_with(slot))).map(|step| if step == "use" { USE.to_owned() } else { step.split(['@', '>']).next().unwrap_or_default().to_owned() }).collect(),
            text: turn.text.clone(),
        }).collect();
        // who goes in first may fall after his part, as in a match; who falls before it has not played it
        Scenario { version: VERSION, title: self.title.clone(), note: format!("{}\n{}", self.text, self.tip), ground: trainings::ground(), you: 1, place, plan, beats, may_die: true, ..Scenario::default() }
    }
}
pub fn of_a_result(name: &str) -> Option<(&'static Wombo, String, usize)> {
    let (what, level) = name.strip_prefix("wombo.")?.split_once('#')?;
    let (id, hero) = what.split_once('.')?;
    Some((Wombo::of(id)?, hero.to_owned(), level.parse().ok().filter(|level| *level < 4)?))
}

// ---- beside the picture
/// How far the combo of this round is: by turn how many of its buttons are pressed.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Played {
    done: BTreeMap<usize, usize>,
    /// The pupil's turn that goes on, and since which loop.
    now: Option<(usize, u32)>,
    /// To whom he has to go first; 0: to the enemies.
    comes_near: Option<u8>,
    spoilt: Option<usize>,
    /// How many seconds he took, by turn.
    took: BTreeMap<usize, f32>,
}
impl Played {
    fn of(&self, beats: &[Beat], k: usize) -> usize {
        self.done.get(&k).copied().unwrap_or(0).min(beats[k].slots.len())
    }
    /// The first turn of this player that waits for this button.
    fn next(&self, beats: &[Beat], player: u8, slot: &str) -> Option<usize> {
        (0..beats.len()).find(|k| beats[*k].player == player && self.of(beats, *k) < beats[*k].slots.len() && beats[*k].slots[self.of(beats, *k)..].iter().any(|one| one == slot))
    }
    /// What the engine tells of a habit. Some: why the pupil's part went wrong.
    pub fn hears(&mut self, beats: &[Beat], player: u8, what: &str, at: u32, is_you: bool) -> Option<String> {
        let words: Vec<&str> = what.split(' ').collect();
        let pressed = |me: &mut Self, slot: &str| {
            let k = me.next(beats, player, slot)?;
            let before = me.of(beats, k);
            let skipped = beats[k].slots[before..].iter().position(|one| one == slot)?;
            me.done.insert(k, before + skipped + 1);
            Some(k)
        };
        match words[..] {
            ["cast", slot] => drop(pressed(self, slot)),
            ["near", whom] if is_you => self.comes_near = whom.parse().ok(),
            ["now", slot] if is_you => (self.comes_near, self.now) = (None, self.next(beats, player, slot).map(|k| (k, at))),
            ["did", slot, took] if is_you => {
                if let Some(k) = pressed(self, slot) {
                    *self.took.entry(k).or_default() += took.parse::<f32>().unwrap_or(0.0);
                }
                self.now = None;
            }
            [how @ ("late" | "early" | "wrong"), slot] if is_you => {
                let k = self.next(beats, player, slot)?;
                (self.spoilt, self.now) = (Some(k), None);
                let why = match how { "late" => "Поздно", "early" => "Рано", _ => "Не на того" };
                return Some(format!("{why}: {}", beats[k].text));
            }
            ["broken"] if is_you && self.spoilt.is_none() => {
                (self.spoilt, self.now) = (self.next_of(beats, player), None);
                return Some("Комбинация сорвалась".into());
            }
            _ => {}
        }
        None
    }
    fn next_of(&self, beats: &[Beat], player: u8) -> Option<usize> {
        (0..beats.len()).find(|k| beats[*k].player == player && self.of(beats, *k) < beats[*k].slots.len())
    }
}
const MANY: usize = 7;
/// What the hero's panel takes at the bottom: a long list stands on it.
const PANEL: f32 = 132.0;
/// The combo turn by turn at the left of the picture, and what the pupil is to press now in its middle.
pub fn beside(ui: &egui::Ui, whole: egui::Rect, task: &Scenario, played: &Played, names: &[String; 11], at: u32) {
    let p = kit::pal(ui);
    let beats = &task.beats;
    // a long one leaves out what the others are to do: it would cover the card and the hero's panel
    let is_long = beats.len() > MANY;
    egui::Area::new(egui::Id::new("wombo beats")).order(egui::Order::Middle).pivot(if is_long { Align2::LEFT_BOTTOM } else { Align2::LEFT_CENTER }).fixed_pos(if is_long { whole.left_bottom() + egui::vec2(14.0, -PANEL) } else { whole.left_center() + egui::vec2(14.0, -whole.height() * 0.04) }).interactable(false).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(14, 11)).show(ui, |ui| {
            ui.set_width(if is_long { 236.0 } else { 286.0 });
            ui.spacing_mut().item_spacing.y = 7.0;
            // the first turn nobody has done: it is the one that goes on
            let goes = (0..beats.len()).find(|k| played.of(beats, *k) < beats[*k].slots.len());
            for (k, beat) in beats.iter().enumerate() {
                let (is_you, is_done) = (beat.player == task.you, played.of(beats, k) >= beat.slots.len());
                let (sign, color) = if played.spoilt == Some(k) { (icons::X_CIRCLE, p.danger) } else if is_done { (icons::CHECK_CIRCLE, p.success) } else if goes == Some(k) { (icons::CARET_CIRCLE_RIGHT, p.accent) } else { (icons::CIRCLE, p.text_tertiary) };
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new(sign).size(17.0).color(color));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(kit::semibold(if is_you { "Вы" } else { names[usize::from(beat.player).min(10)].as_str() }, 13.0).color(if is_you { p.gold } else if is_done { p.text_tertiary } else { p.text }));
                            if is_you {
                                keys(ui, &beat.slots);
                            }
                            if let Some(took) = played.took.get(&k) {
                                ui.label(RichText::new(format!("{took:.1} с")).size(11.5).color(p.success));
                            }
                        });
                        if is_long && !is_you && goes != Some(k) {
                            return;
                        }
                        ui.add(egui::Label::new(RichText::new(&beat.text).size(12.5).color(if is_done { p.text_tertiary } else if is_you { p.text } else { p.text_secondary })).wrap());
                    });
                });
            }
        });
    });
    let to = played.comes_near.map(|whom| match names.get(usize::from(whom)) { Some(name) if whom > 0 => format!("Подойдите к герою {name}"), _ => "Подойдите к врагам".to_owned() });
    let (text, slot) = match played.now {
        Some((k, _)) => (beats[k].text.as_str(), beats[k].slots.get(played.of(beats, k)).map(String::as_str)),
        None => match &to { Some(to) => (to.as_str(), None), None => return },
    };
    // it grows out of nothing when the turn comes
    let since = played.now.map_or(1.0, |(_, since)| (at.saturating_sub(since) as f32 / 4.0).min(1.0));
    egui::Area::new(egui::Id::new("wombo now")).order(egui::Order::Foreground).pivot(Align2::CENTER_CENTER).fixed_pos(egui::pos2(whole.center().x, whole.top() + whole.height() * 0.29)).interactable(false).show(ui.ctx(), |ui| {
        egui::Frame::new().fill(Color32::from_black_alpha(190)).stroke(egui::Stroke::new(2.0, p.gold)).corner_radius(12).inner_margin(egui::Margin::symmetric(20, 12)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                if let Some(slot) = slot {
                    ui.label(RichText::new(key(slot)).size(26.0 + 8.0 * since).strong().color(p.gold));
                }
                ui.label(RichText::new(text).size(20.0).strong().color(Color32::WHITE));
            });
        });
    });
    ui.ctx().request_repaint();
}
fn keys(ui: &mut egui::Ui, slots: &[String]) {
    let p = kit::pal(ui);
    for slot in slots {
        let key = key(slot);
        if key.is_empty() {
            continue;
        }
        egui::Frame::new().fill(p.control).stroke(egui::Stroke::new(1.0, p.gold)).corner_radius(4).inner_margin(egui::Margin::symmetric(5, 0)).show(ui, |ui| ui.label(kit::semibold(key, 12.0).color(p.gold)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_hero_of_every_combo_has_a_part() {
        assert!(all().len() >= 30, "{}", all().len());
        for one in all() {
            assert!((4..=5).contains(&one.roster.len()), "{}", one.id);
            assert!(!one.sources.is_empty() && !one.text.is_empty() && !one.tip.is_empty(), "{}", one.id);
            assert_eq!(all().iter().filter(|other| other.id == one.id).count(), 1, "{}", one.id);
            for (k, member) in one.roster.iter().enumerate() {
                assert!(one.turns.iter().any(|turn| turn.who == k), "{} {}", one.id, member.hero);
                for level in 0..4 {
                    let made = one.scenario(&member.hero, level);
                    assert_eq!(made.lacks(), None, "{} {level}", one.id);
                    assert_eq!(Scenario::read(&made.write()).as_ref(), Ok(&made), "{} {level}", one.id);
                    assert_eq!(made.who().into_iter().find(|who| who.0 == 1).map(|who| who.1), Some(member.hero.clone()));
                    assert!(made.beats.iter().all(|beat| !beat.slots.is_empty()), "{}", one.id);
                }
                let (of, hero, level) = of_a_result(&one.result_of(&member.hero, 2)).unwrap();
                assert_eq!((of.id.as_str(), hero.as_str(), level), (one.id.as_str(), member.hero.as_str(), 2));
            }
        }
    }
    #[test]
    fn a_turn_is_followed() {
        let beats = [("Ability1", 1), ("Heroic", 2), ("Heroic", 1)].map(|(slot, player)| Beat { player, slots: vec![slot.into()], text: slot.into() });
        let mut played = Played::default();
        assert!(played.hears(&beats, 1, "now Ability1", 5, true).is_none() && played.now == Some((0, 5)));
        played.hears(&beats, 1, "did Ability1 0.4", 9, true);
        played.hears(&beats, 2, "cast Heroic", 12, false);
        assert_eq!(played.done.len(), 2);
        assert_eq!(played.hears(&beats, 1, "late Heroic", 60, true).as_deref(), Some("Поздно: Heroic"));
        assert!(played.hears(&beats, 1, "broken", 60, true).is_none() && played.spoilt == Some(2));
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
