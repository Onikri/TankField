//! A scenario: who stands where, what is to be done, within what, and what happens meanwhile. One file of text (JSON) that can be given to
//! others; it knows no players' names and no paths. `place` are the units as `Arena` of play/live.rs writes them; `land` a map of the map
//! editor's, its files by their names, when the scenario stands on one of one's own. Its missions come one after another, each with a scene
//! that shows what is to be done, a count down, and goals and events of its own. The older tasks (`tank-field-task 1`) are read as well.
use super::chance::Other;
use super::habit::Habit;
use super::plan::{Act, Plan};
use hots_map_project::{Project, Shot};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 2;
/// What Alpha 7.1 cannot read or would leave out without a word, as it stands in the file (a quotation mark within the user's own words has a backslash
/// before it). Only a file with any of it says version 2.
const SINCE_2: [&str; 23] = [
    "\"cooldown ", "\"charge ", "\"buff ", "\"is\": \"cooldown\"", "\"is\": \"charges\"", "\"is\": \"effect\"", "\"is\": \"talent\"", "\"is\": \"deal\"", "\"is\": \"heal\"", "\"is\": \"spare\"", "\"is\": \"combo\"",
    "\"is\": \"between\"", "\"rules\":", "\"apart\":", "\"spread\":", "\"others\":", "\"mirror\":", "\"once\":", "\"judge\":", "\"siege\":", "\"after", "\"use\"", "@most",
];
pub const ENDING: &str = "tfscenario";
pub const MOST_MISSIONS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leader {
    pub player: u8,
    /// ailib_h.galaxy, 7 the easiest to 13 the best; 14 is our own above it (`MASTER` of play/tactics.rs).
    pub difficulty: u8,
}
/// Every one of them has to be reached, in any order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Goal {
    /// This player's hero is killed; 0: every hero of the other side, one after another.
    Kill { player: u8 },
    /// No unit of the kind is left to these players: a tower, a camp, a wave.
    Destroy { kind: String, players: Vec<u8> },
    /// So many of the other side's heroes in all, the same one as often as he comes back.
    Slay { count: u8 },
    /// Until the time is over.
    Survive,
    /// One's own hero comes there...
    Reach { zone: [f32; 3] },
    /// ... and stands there so long in all.
    Hold { zone: [f32; 3], seconds: f32 },
    /// So many abilities of this player's habit (0: of anybody's) have not hit.
    Dodge { player: u8, count: u32 },
    /// The pupil's own abilities have hit him (0: anybody of theirs) so often.
    Land { player: u8, count: u32 },
    /// The pupil has been so near to this hero for so long in all.
    Stay { player: u8, reach: f32, seconds: f32 },
    /// One's part of a combo of several heroes (`Habit::judge`), in time; what goes wrong in it ends the task.
    Combo { count: u32 },
    /// The pupil has taken so much life from this hero (0: from all of the other side), or given so much back to him (0: to all of his own).
    Deal { player: u8, amount: f32 },
    Heal { player: u8, amount: f32 },
    /// He has lost no more than so much by this hero (0: by all of them) until all else is done or the time is over.
    Spare { player: u8, amount: f32 },
}
impl Goal {
    /// It is kept to, not reached.
    pub fn is_a_limit(&self) -> bool {
        matches!(self, Self::Survive | Self::Spare { .. })
    }
}
/// Nothing but the time can end it.
pub fn needs_time(goals: &[Goal]) -> bool {
    goals.contains(&Goal::Survive) || !goals.is_empty() && goals.iter().all(Goal::is_a_limit)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum When {
    /// Seconds from the beginning.
    Time { seconds: f32 },
    /// ... or so many as comes out, between these two: others at every try.
    Between { from: f32, to: f32 },
    /// The user presses it, as often as he likes.
    Key { combo: String },
    /// One's own hero comes into the zone.
    Enter { zone: [f32; 3] },
    /// The hero of this player has died.
    Death { player: u8 },
    /// The hero of this player has less life than so many percent.
    Weak { player: u8, percent: f32 },
    /// An ability of this player's habit has hit, or has not, so often; the pupil's own have hit him so often.
    Struck { player: u8, count: u32 },
    Missed { player: u8, count: u32 },
    Landed { player: u8, count: u32 },
    /// No unit of the kind is left to these players.
    Gone { kind: String, players: Vec<u8> },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Does {
    /// Words over the picture.
    Say { text: String, seconds: f32 },
    /// Units, side by side; `attack`: they go there and fight on the way.
    Units {
        kind: String,
        player: u8,
        count: u8,
        at: [f32; 2],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attack: Option<[f32; 2]>,
        /// Somewhere in so wide a circle about the place.
        #[serde(default, skip_serializing_if = "is_nothing")]
        spread: f32,
    },
    /// The map's own waves of minions.
    Waves { on: bool },
    /// Shares of the most there can be, in percent.
    Vitals { player: u8, life: f32, energy: f32 },
    /// Cooldowns, mana and life as new.
    Refresh { player: u8 },
    /// Every quest of the hero is done.
    Quests { player: u8 },
    /// The hero is led by the game's AI from now on, or stands.
    Ai { player: u8, on: bool, difficulty: u8 },
    /// The hero goes there, fighting on the way or not.
    Go { player: u8, to: [f32; 2], attack: bool, #[serde(default, skip_serializing_if = "is_nothing")] spread: f32 },
    /// The AI leads the hero after another one, wherever that goes (play/hands.rs, `hunt`).
    Hunt { player: u8, prey: u8, difficulty: u8 },
    /// The hero stands there at once, alive and as new.
    Bring { player: u8, to: [f32; 2], #[serde(default, skip_serializing_if = "is_nothing")] spread: f32 },
    /// One of the user's animations (animations/mod.rs); empty: it stops.
    Animate { player: u8, name: String },
    Level { player: u8, level: u8 },
    /// The hero does this over and over (habit.rs), whoever has led him till now.
    Behave { player: u8, habit: Habit },
    /// He has none any more.
    Free { player: u8 },
    /// Every unit of the kind goes.
    Away { kind: String },
    /// The match slows down or goes on as always.
    Speed { speed: f32 },
    /// A behavior of the game's data comes upon the hero or goes, or an effect of them strikes him, by that player's hero (0: by himself). `seconds` 0:
    /// as the data say.
    Effect { player: u8, name: String, how: How, by: u8, seconds: f32 },
    /// The button of this slot is ready in so many seconds, whatever ability lies there.
    Cooldown { player: u8, slot: String, seconds: f32 },
    /// It has so many charges.
    Charges { player: u8, slot: String, left: u8 },
    /// "TIER:BUTTON", both from 1: in the place of the other one of its tier, or the tier is free again.
    Talent { player: u8, talent: String, on: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    Put,
    Take,
    Strike,
}
fn is_nothing(x: &f32) -> bool {
    *x == 0.0
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub when: When,
    pub does: Does,
}
/// A mark on the ground: a zone (middle and a point of its border) or an arrow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawn {
    pub zone: bool,
    pub color: u8,
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// All of it, when it is more than the older two (ar/figure.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<crate::ar::figure::Figure>,
}
/// One of the tasks of a scenario that come one after another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mission {
    pub title: String,
    /// What the pupil reads while it is counted down.
    pub note: String,
    /// What sets it off, from the end of the one before on.
    pub starts: When,
    /// The match rests while the camera shows this.
    pub scene: Vec<Shot>,
    /// ... or this instead: who and what the mission is about, as all stand when it is set off (missions.rs, `scene_of`).
    pub by_itself: bool,
    /// So many seconds are counted down before the match goes on.
    pub countdown: u8,
    pub goals: Vec<Goal>,
    /// As of the whole scenario, from the mission's own beginning on.
    pub seconds: u32,
    pub steps: Vec<Step>,
}
impl Default for Mission {
    fn default() -> Self {
        Self { title: String::new(), note: String::new(), starts: When::Time { seconds: 0.0 }, scene: Vec::new(), by_itself: false, countdown: 3, goals: Vec::new(), seconds: 0, steps: Vec::new() }
    }
}
/// One turn in a combo of several heroes: whose it is, the buttons he presses in it, and what it is for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub player: u8,
    pub slots: Vec<String>,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scenario {
    pub version: u32,
    pub title: String,
    /// What the pupil reads before it begins.
    pub note: String,
    /// The map below, by its name in the client's list (engine_training.rs).
    pub ground: String,
    pub you: u8,
    pub leaders: Vec<Leader>,
    pub goals: Vec<Goal>,
    /// Whose heroes have to stay alive, beside one's own.
    pub guard: Vec<u8>,
    /// One's own hero may die.
    pub may_die: bool,
    /// 0: as long as one likes.
    pub seconds: u32,
    /// No more than so many (0: as many as one likes).
    pub abilities: u32,
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missions: Vec<Mission>,
    /// What happens after what (plan.rs). It says when the scenario is won, beside the goals and missions if there are any.
    #[serde(skip_serializing_if = "Plan::is_empty")]
    pub plan: Plan,
    /// No more than so many abilities of the others' habits may hit (0: as many as there are).
    pub hits: u32,
    /// No more than so many percent of the damage of the pupil's weapon may be lost because it waited for him to shoot (0: it is not counted).
    pub lost: u32,
    /// The pupil sees only what his own side sees; on the client's own grounds (engine_training.rs, `has_our_script`).
    pub fog: bool,
    /// Nobody of these may ever have less life than so many percent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub healthy: Vec<(u8, f32)>,
    /// Seconds within which it is done very well, and well; 0: no medals.
    pub medals: [f32; 2],
    /// The pupil chooses one of four levels before it begins: the habits play better or worse by it (habit.rs, `eased`).
    pub by_level: bool,
    pub marks: Vec<Drawn>,
    /// Who may come out instead, and the line about which left and right may change places: another draw at every try (chance.rs).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Other>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirror: Option<[f32; 2]>,
    /// The combo of several heroes, told step by step beside the picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<Beat>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub land: BTreeMap<String, Value>,
    pub place: Vec<String>,
}
/// A decoration or an order in a file somebody else has made is one line: nothing but these come into the placement. All that `arena` of
/// play/tactics.rs writes has to be among them, what is upon a hero as well (`of` of play/conditions.rs: the last three).
const PLACED: [&str; 13] = ["look", "hero", "unit", "move", "vitals", "level", "talent", "stacks", "owner", "#", "cooldown", "charge", "buff"];
pub const NO_TIME: &str = "Чтобы продержаться или не получить лишнего урона, нужно время: сколько секунд?";
const BROKEN: &str = "Файл сценария повреждён";
impl Scenario {
    /// The same one at the level the pupil has chosen.
    pub fn at_level(&self, level: usize) -> Self {
        let mut new = self.clone();
        let steps = new.missions.iter_mut().flat_map(|one| &mut one.steps).chain(&mut new.steps).map(|step| &mut step.does);
        let nodes = new.plan.nodes.iter_mut().filter_map(|node| if let Act::Do { does } = &mut node.what { Some(does) } else { None });
        for does in steps.chain(nodes) {
            if let Does::Behave { habit, .. } = does {
                habit.eased(level);
            }
        }
        new
    }
    pub fn read(text: &str) -> Result<Self, String> {
        let text = text.trim_start_matches('\u{feff}');
        if text.starts_with(old::FIRST) {
            return old::read(text).ok_or_else(|| "Файл задачи повреждён".to_owned());
        }
        let version = serde_json::from_str::<Value>(text).map_err(|_| "Это не файл сценария".to_owned())?["version"].as_u64().ok_or("Это не файл сценария")?;
        if version > u64::from(VERSION) {
            return Err("Сценарий сделан в более новой версии программы".to_owned());
        }
        Self::whole(text).map_err(|why| format!("{BROKEN}: {why}"))
    }
    /// What the text says, or only what is wrong in it.
    fn whole(text: &str) -> Result<Self, String> {
        let scenario = Self { version: VERSION, ..serde_json::from_str(text).map_err(|why| why.to_string())? };
        scenario.is_whole().map(|()| scenario)
    }
    pub fn write(&self) -> String {
        let write = |version: u32| serde_json::to_string_pretty(&Self { version, ..self.clone() }).unwrap_or_default();
        let text = write(1);
        if SINCE_2.iter().any(|new| text.contains(new)) { write(VERSION) } else { text }
    }
    /// What of it can be said wrong by a file, in the user's words.
    fn is_whole(&self) -> Result<(), String> {
        let player = |player: u8| (1..=10).contains(&player);
        let real = |all: &[f32]| all.iter().all(|x| x.is_finite());
        let goals = self.missions.iter().flat_map(|one| &one.goals).chain(&self.goals).chain(self.plan.goals()).all(|goal| match goal {
            Goal::Kill { player } | Goal::Dodge { player, .. } | Goal::Land { player, .. } => *player <= 10,
            Goal::Deal { player, amount } | Goal::Heal { player, amount } | Goal::Spare { player, amount } => *player <= 10 && real(&[*amount]),
            Goal::Stay { player: one, reach, seconds } => player(*one) && real(&[*reach, *seconds]),
            Goal::Destroy { kind, .. } => !kind.is_empty(),
            Goal::Survive | Goal::Slay { .. } | Goal::Combo { .. } => true,
            Goal::Reach { zone } => real(zone),
            Goal::Hold { zone, seconds } => real(zone) && real(&[*seconds]),
        });
        let when = |when: &When| match when {
            When::Time { seconds } => real(&[*seconds]),
            When::Between { from, to } => real(&[*from, *to]),
            When::Key { .. } => true,
            When::Enter { zone } => real(zone),
            When::Death { player: one } | When::Weak { player: one, .. } => player(*one),
            When::Struck { player, .. } | When::Missed { player, .. } | When::Landed { player, .. } => *player <= 10,
            When::Gone { kind, .. } => is_a_name(kind),
        };
        let missions = self.missions.len() <= MOST_MISSIONS && self.missions.iter().all(|one| when(&one.starts) && one.scene.len() <= hots_map_project::story::MOST_SHOTS);
        let plan = self.plan.is_whole() && self.plan.whens().all(when);
        let deeds = self.missions.iter().flat_map(|one| &one.steps).chain(&self.steps).map(|step| (Some(&step.when), &step.does)).chain(self.plan.does().map(|does| (None, does)));
        let steps = deeds.into_iter().all(|(starts, does)| {
            starts.is_none_or(when) && (match does {
                Does::Behave { player: one, habit } => player(*one) && habit.is_real(),
                Does::Free { player: one } => player(*one),
                Does::Away { kind } => is_a_name(kind),
                Does::Units { kind, player, at, attack, spread, .. } => is_a_name(kind) && *player <= 15 && real(at) && real(&[*spread]) && attack.is_none_or(|to| real(&to)),
                Does::Vitals { player: one, .. } | Does::Refresh { player: one } | Does::Quests { player: one } | Does::Ai { player: one, .. } | Does::Animate { player: one, .. } | Does::Level { player: one, .. } => player(*one),
                Does::Go { player: one, to, spread, .. } | Does::Bring { player: one, to, spread } => player(*one) && real(to) && real(&[*spread]),
                Does::Effect { player: one, name, by, seconds, .. } => player(*one) && *by <= 10 && (name.is_empty() || is_a_name(name)) && real(&[*seconds]),
                Does::Cooldown { player: one, slot, seconds } => player(*one) && is_a_name(slot) && real(&[*seconds]),
                Does::Charges { player: one, slot, .. } => player(*one) && is_a_name(slot),
                Does::Talent { player: one, talent, .. } => player(*one) && talent.chars().all(|c| c.is_ascii_digit() || c == ':'),
                Does::Hunt { player: one, prey, .. } => player(*one) && player(*prey),
                Does::Say { .. } | Does::Waves { .. } | Does::Speed { .. } => true,
            })
        });
        let people = player(self.you) && self.guard.iter().all(|one| player(*one)) && self.leaders.iter().all(|led| player(led.player)) && self.healthy.iter().all(|one| player(one.0))
            && self.others.iter().all(|one| player(one.player) && one.heroes.iter().all(|hero| is_a_name(hero))) && self.mirror.is_none_or(|at| real(&at));
        let strange = self.place.iter().find(|line| line.contains('\t') || !PLACED.contains(&line.split_whitespace().next().unwrap_or("#")));
        if let Some(line) = strange {
            return Err(format!("непонятная строка в расстановке: «{}»", line.chars().take(60).collect::<String>()));
        }
        let parts = [(people, "в правилах назван игрок, которого не бывает"), (goals, "ошибка в одной из целей"), (steps, "ошибка в одном из событий или действий"), (missions, "ошибка в одном из заданий"), (plan, "ошибка в узлах или связях плана")];
        if let Some((_, why)) = parts.iter().find(|part| !part.0) {
            return Err((*why).to_owned());
        }
        Ok(())
    }
    /// What it lacks to be played.
    pub fn lacks(&self) -> Option<&'static str> {
        if self.title.trim().is_empty() {
            Some("Назовите сценарий")
        } else {
            self.lacks_to_play()
        }
    }
    pub fn lacks_to_play(&self) -> Option<&'static str> {
        if self.goals.is_empty() && self.missions.is_empty() && self.plan.is_empty() {
            return Some("Добавьте хотя бы одну цель, задание или план");
        }
        if let Some((_, why)) = self.plan.lacks() {
            return Some(why);
        }
        let planned: Vec<Step> = self.plan.nodes.iter().filter_map(|node| match &node.what {
            Act::Do { does } => Some(Step { when: When::Time { seconds: 0.0 }, does: does.clone() }),
            Act::Wait { when } => Some(Step { when: when.clone(), does: Does::Waves { on: true } }),
            _ => None,
        }).collect();
        let tasks: Vec<Goal> = self.plan.goals().filter(|goal| !goal.is_a_limit()).cloned().collect();
        if let Some(why) = self.part_lacks(&tasks, 0, &planned) {
            return Some(why);
        }
        if self.missions.iter().any(|one| one.goals.is_empty()) {
            return Some("У задания нет цели");
        }
        if self.missions.iter().any(|one| matches!(&one.starts, When::Enter { zone } if zone[2] <= 0.0)) {
            return Some("У задания не обведена зона, где оно начинается");
        }
        if self.missions.iter().any(|one| matches!(&one.starts, When::Key { combo } if combo.is_empty())) {
            return Some("У задания по клавише не выбрана клавиша");
        }
        let parts = std::iter::once((&self.goals, self.seconds, &self.steps)).chain(self.missions.iter().map(|one| (&one.goals, one.seconds, &one.steps)));
        // with a plan or missions it is they that end it
        let is_all = self.missions.is_empty() && self.plan.is_empty();
        let limits = self.goals.iter().any(|goal| matches!(goal, Goal::Spare { .. }));
        if is_all && limits && needs_time(&self.goals) && self.seconds == 0 || self.missions.iter().any(|one| needs_time(&one.goals) && one.seconds == 0) {
            return Some(NO_TIME);
        }
        parts.into_iter().find_map(|(goals, seconds, steps)| self.part_lacks(goals, seconds, steps))
    }
    pub(super) fn part_lacks(&self, goals: &[Goal], seconds: u32, steps: &[Step]) -> Option<&'static str> {
        if goals.contains(&Goal::Survive) && seconds == 0 {
            Some(NO_TIME)
        } else if goals.iter().any(|goal| matches!(goal, Goal::Reach { zone } | Goal::Hold { zone, .. } if zone[2] <= 0.0)) {
            Some("У цели не обведена зона")
        } else if steps.iter().any(|step| matches!(&step.when, When::Enter { zone } if zone[2] <= 0.0)) {
            Some("У события не обведена зона")
        } else if steps.iter().any(|step| matches!(&step.does, Does::Units { at, .. } | Does::Go { to: at, .. } | Does::Bring { to: at, .. } if *at == [0.0; 2])) {
            Some("У события не показано место на поле")
        } else if steps.iter().any(|step| matches!(&step.does, Does::Effect { name, .. } if name.is_empty())) {
            Some("Не выбран эффект, который надо наложить")
        } else if steps.iter().any(|step| matches!(&step.does, Does::Talent { talent, .. } if talent.is_empty())) {
            Some("Не выбран талант")
        } else if steps.iter().any(|step| matches!(&step.does, Does::Behave { habit, .. } if habit.lacks_a_place())) {
            Some("У повадки не показаны область или маршрут")
        } else if steps.iter().any(|step| matches!(&step.does, Does::Hunt { player, .. } if *player == self.you)) {
            Some("Преследовать должен другой герой, а не игрок")
        } else if goals.iter().any(|goal| matches!(goal, Goal::Kill { player } if *player == self.you)) {
            Some("Цель не может быть вашим же героем")
        } else if steps.iter().any(|step| matches!(&step.when, When::Key { combo } if combo.is_empty())) {
            Some("У события по клавише не выбрана клавиша")
        } else {
            None
        }
    }
    /// The players whose heroes stand there, and how many talents the one with the most has.
    pub fn heroes(&self) -> (Vec<u8>, usize) {
        let lines = self.place.iter().filter_map(|line| line.strip_prefix("hero ")).map(|line| line.split_whitespace().collect::<Vec<_>>());
        let all: Vec<(u8, usize)> = lines.filter_map(|words| Some((words.first()?.parse().ok()?, words.get(5).map_or(0, |talents| talents.split(',').count())))).collect();
        (all.iter().map(|hero| hero.0).collect(), all.iter().map(|hero| hero.1).max().unwrap_or(0))
    }
    /// The heroes' names in the data, by player.
    pub fn who(&self) -> Vec<(u8, String)> {
        self.place.iter().filter_map(|line| line.strip_prefix("hero ")).filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?.parse().ok()?, words.next()?.to_owned()))
        }).collect()
    }
    pub fn every_habit(&self) -> impl Iterator<Item = (u8, &Habit)> {
        let of_the_missions = self.missions.iter().flat_map(|one| &one.steps);
        self.steps.iter().chain(of_the_missions).map(|step| &step.does).chain(self.plan.does()).filter_map(|does| if let Does::Behave { player, habit } = does { Some((*player, habit)) } else { None })
    }
    /// Where each of the heroes stands, and which way it looks.
    pub fn places(&self) -> Vec<(u8, [f32; 2], f32)> {
        let mut all: Vec<(u8, [f32; 2], f32)> = Vec::new();
        let mut is_hero = false;
        for line in &self.place {
            let words: Vec<&str> = line.split_whitespace().collect();
            let number = |k: usize| words.get(k).and_then(|word| word.parse::<f32>().ok());
            match words.first() {
                Some(&"hero") => {
                    is_hero = true;
                    if let (Some(player), Some(x), Some(y)) = (number(1), number(3), number(4)) {
                        all.push((player as u8, [x, y], 270.0));
                    }
                }
                Some(&"unit") => is_hero = false,
                Some(&"move") if is_hero => {
                    if let (Some(last), Some(x), Some(y), Some(facing)) = (all.last_mut(), number(2), number(3), number(4)) {
                        (last.1, last.2) = ([x, y], facing);
                    }
                }
                _ => {}
            }
        }
        all
    }
    /// Without the heroes of these players: all that `arena` of play/tactics.rs has written about each goes.
    pub fn without(mut self, players: &[u8]) -> Self {
        let mut goes = false;
        self.place.retain(|line| {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("look" | "hero") => goes = words.next().and_then(|player| player.parse().ok()).is_some_and(|player| players.contains(&player)),
                Some("unit") => goes = false,
                _ => {}
            }
            !goes
        });
        self.leaders.retain(|led| !players.contains(&led.player));
        self.guard.retain(|player| !players.contains(player));
        self.others.retain(|one| !players.contains(&one.player));
        self
    }
    /// The map of one's own it stands on.
    pub fn project(&self, folder: &Path) -> Option<Result<Project, String>> {
        if self.land.is_empty() {
            return None;
        }
        Some(self.unpack(folder).and_then(|()| Project::open(folder).map_err(|why| why.to_string())))
    }
    /// What the engine's map of it is built from; 0: the ground is as the game has it.
    pub fn shape(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        const OF_THE_GROUND: [&str; 3] = ["земля.json", "краска.json", "линии.json"];
        let parts: Vec<String> = OF_THE_GROUND.iter().filter_map(|name| self.land.get(*name)).map(Value::to_string).filter(|text| !matches!(text.as_str(), "[]" | "{}")).collect();
        if parts.is_empty() {
            return 0;
        }
        let mut hasher = DefaultHasher::new();
        parts.hash(&mut hasher);
        hasher.finish().max(1)
    }
    /// The map's files into a folder that is this one's alone.
    pub fn unpack(&self, folder: &Path) -> Result<(), String> {
        std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        for (name, what) in &self.land {
            // a file from somebody else names no other place
            if name.contains(['/', '\\', ':']) || !name.ends_with(".json") {
                return Err("Карта сценария повреждена".to_owned());
            }
            std::fs::write(folder.join(name), what.to_string()).map_err(|why| why.to_string())?;
        }
        Ok(())
    }
}
fn is_a_name(kind: &str) -> bool {
    !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphanumeric() || "_@".contains(c))
}
/// The files of a map as a scenario keeps them. Its history stays at home.
pub fn land_of(folder: &Path) -> BTreeMap<String, Value> {
    const LEFT: &str = "история.json";
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    files.filter(|file| file.extension().is_some_and(|ending| ending == "json")).filter_map(|file| {
        let name = file.file_name()?.to_string_lossy().into_owned();
        (name != LEFT).then_some(())?;
        Some((name, serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?))
    }).collect()
}

/// A scenario of the library.
#[derive(Clone)]
pub struct Entry {
    pub file: PathBuf,
    pub what: Result<Scenario, String>,
}
pub fn folder() -> PathBuf {
    crate::portable_state_root().join("scenarios")
}
/// All of them; the tasks kept by the versions before lie where the lessons keep their files.
pub fn all() -> Vec<Entry> {
    let of = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    let own = of(folder()).filter(|file| file.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(ENDING)));
    let old = of(super::folder().join("tasks")).filter(|file| file.to_string_lossy().ends_with(".task.txt"));
    let mut all: Vec<Entry> = own.chain(old).filter_map(|file| Some(Entry { what: Scenario::read(&std::fs::read_to_string(&file).ok()?), file })).collect();
    let title = |entry: &Entry| entry.what.as_ref().map_or_else(|_| entry.file.to_string_lossy().to_lowercase(), |what| what.title.to_lowercase());
    all.sort_by_cached_key(title);
    all
}
fn free(title: &str) -> PathBuf {
    let plain: String = title.chars().map(|c| if c.is_alphanumeric() || " -_,".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
    let name = if plain.is_empty() { "Сценарий".to_owned() } else { plain };
    (1..).map(|k| folder().join(if k == 1 { format!("{name}.{ENDING}") } else { format!("{name} {k}.{ENDING}") })).find(|file| !file.exists()).unwrap_or_default()
}
/// Into the library: in the place of `file`, or as a new one. An old task becomes a file of the new kind beside it. What could not be read again is not
/// written, and the file that was there stays as it was.
pub fn keep(what: &Scenario, file: Option<&Path>) -> Result<PathBuf, String> {
    let file = file.filter(|file| file.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(ENDING))).map_or_else(|| free(&what.title), Path::to_path_buf);
    let text = what.write();
    Scenario::whole(&text).map_err(|why| format!("Сценарий не сохранён: {why}"))?;
    let new = file.with_extension("new");
    std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&new, text)).and_then(|()| std::fs::rename(&new, &file)).map_err(|why| format!("Сценарий не сохранился: {why}"))?;
    Ok(file)
}

/// The tasks of the versions before:
///
///     tank-field-task 1
///     title ... | map own|TITLE | you 1 | ai 6 13 | goal kill 6 | goal survive | goal reach X Y R | seconds 8 | abilities 3 | place, then the units
mod old {
    use super::{Goal, Leader, Scenario};
    pub const FIRST: &str = "tank-field-task 1";
    pub fn read(text: &str) -> Option<Scenario> {
        let mut lines = text.lines();
        lines.next()?;
        let mut task = Scenario { version: 1, ..Scenario::default() };
        while let Some(line) = lines.next() {
            let (word, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
            let words: Vec<&str> = rest.split_whitespace().collect();
            match word {
                "title" => task.title = rest.to_owned(),
                "map" => task.ground = if rest == "own" { crate::engine_training::DEFAULT.to_owned() } else { super::ground_called(rest).unwrap_or_default() },
                "you" => task.you = rest.parse().ok()?,
                "ai" => task.leaders.push(Leader { player: words.first()?.parse().ok()?, difficulty: words.get(1)?.parse().ok()? }),
                "seconds" => task.seconds = rest.parse().ok()?,
                "abilities" => task.abilities = rest.parse().ok()?,
                "goal" => task.goals.push(match words[..] {
                    ["kill", player] => Goal::Kill { player: player.parse().ok()? },
                    ["survive"] => Goal::Survive,
                    ["reach", x, y, r] => Goal::Reach { zone: [x.parse().ok()?, y.parse().ok()?, r.parse().ok()?] },
                    _ => return None,
                }),
                "place" => task.place = lines.by_ref().map(str::to_owned).collect(),
                _ => {}
            }
        }
        (task.is_whole().is_ok() && task.seconds > 0 && !task.place.is_empty()).then_some(task)
    }
}
/// The field with this title, in the client's words or in those of the game's data.
pub fn ground_called(title: &str) -> Option<String> {
    let plain = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let is_it = |name: &str, slug: &str| plain(name) == plain(title) || plain(slug) == plain(title);
    let known = crate::ui::MAPS.iter().find(|(name, slug)| is_it(name, slug)).map(|map| map.1.to_owned());
    // maps of one name have their file's name behind it
    let other = |field: &crate::engine_training::Field| is_it(field.name.strip_suffix(&format!(" ({})", field.slug)).unwrap_or(&field.name), &field.slug);
    known.or_else(|| crate::engine_training::every_field().into_iter().find(other).map(|field| field.slug))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one() -> Scenario {
        Scenario {
            version: VERSION, title: "Отбить лагерь".into(), note: "Держитесь у ворот".into(), ground: "tank-field".into(), you: 1, leaders: vec![Leader { player: 6, difficulty: 13 }],
            goals: vec![Goal::Kill { player: 6 }, Goal::Hold { zone: [10.0, 20.0, 3.0], seconds: 5.0 }, Goal::Destroy { kind: "TownCannonTowerL2".into(), players: vec![12] }],
            guard: vec![2], seconds: 30, abilities: 4,
            steps: vec![
                Step { when: When::Time { seconds: 3.0 }, does: Does::Say { text: "Идут".into(), seconds: 2.0 } },
                Step { when: When::Key { combo: "F6".into() }, does: Does::Units { kind: "Footman".into(), player: 12, count: 4, at: [1.0, 2.0], attack: Some([5.0, 6.0]), spread: 2.0 } },
            ],
            missions: vec![Mission {
                title: "Ганг".into(), starts: When::Enter { zone: [30.0, 40.0, 4.0] }, scene: vec![Shot { text: "Вас ждут".into(), ..Default::default() }], goals: vec![Goal::Survive, Goal::Slay { count: 2 }], seconds: 45,
                steps: vec![Step { when: When::Time { seconds: 0.0 }, does: Does::Hunt { player: 6, prey: 1, difficulty: 14 } }, Step { when: When::Time { seconds: 0.0 }, does: Does::Bring { player: 6, to: [50.0, 50.0], spread: 0.0 } }], ..Default::default()
            }],
            marks: vec![Drawn { zone: true, color: 2, from: [10.0, 20.0], to: [13.0, 20.0], figure: None }],
            place: ["look 1 - -", "hero 1 Jaina 20 30 10 1:1,4:2", "move 0 20.5 30 90", "vitals 0 100 50", "look 6 - -", "hero 6 Raynor 25 30 10", "move 0 25 30 180", "stacks 6 - 0", "unit Footman 12 4 5", "move 0 4 5 0"].map(str::to_owned).to_vec(),
            ..Default::default()
        }
    }
    #[test]
    fn a_file_and_back() {
        assert_eq!(Scenario::read(&one().write()), Ok(one()));
        assert!(Scenario::read("{}").is_err() && Scenario::read("{\"version\": 9}").is_err() && Scenario::read("").is_err());
        assert_eq!(one().lacks(), None);
        let mut bad = one();
        bad.missions[0].seconds = 0;
        assert!(bad.lacks().is_some());
        let mut bad = one();
        bad.place.push("open\tC:\\x\ty".into());
        assert!(Scenario::read(&bad.write()).is_err());
    }
    /// All that the engine writes of what stands there can be read again: a button pressed while the builder was open made a file nobody could open.
    #[test]
    fn what_the_engine_places() {
        use hots_play::play::live::{line, Command::*};
        let at = [20.0, 30.0];
        let mut hurt = one();
        hurt.place = [
            Look { player: 1, skin: String::new(), mount: String::new() },
            Hero { player: 1, hero: "Raynor".into(), at, level: 10, talents: vec!["1:1".into()] },
            Stacks { player: 1, quest: "RaynorQuest".into(), count: 3 },
            Move { unit: 0, at, facing: 90.0 },
            Vitals { unit: 0, life: 900.5, energy: 400.0 },
            Cooldown { unit: 0, link: "Abil/RaynorPenetratingRound".into(), left: 8.1875 },
            Charge { unit: 0, link: "Abil/Some".into(), used: 1.0, left: 2.5 },
            Buff { unit: 0, name: "Stun".into(), by: 6, count: 1, lasts: 1.5 },
            Unit { kind: "Footman".into(), player: 12, at },
        ].iter().map(line).collect();
        assert_eq!(Scenario::read(&hurt.write()), Ok(hurt.clone()));
        // he goes with all that is upon him
        assert_eq!(hurt.without(&[1]).place, ["unit Footman 12 20 30"]);
    }
    /// All that came on 2027-01-02 goes into a file and comes back, and what is not chosen yet is said.
    #[test]
    fn the_newer_deeds_and_goals() {
        let at_once = |does: Does| Step { when: When::Between { from: 1.0, to: 4.0 }, does };
        let all = Scenario {
            goals: vec![Goal::Deal { player: 6, amount: 2000.0 }, Goal::Heal { player: 0, amount: 500.0 }, Goal::Spare { player: 0, amount: 900.0 }],
            steps: vec![
                at_once(Does::Effect { player: 1, name: "Stun".into(), how: How::Put, by: 6, seconds: 1.5 }), at_once(Does::Cooldown { player: 1, slot: "Ability1".into(), seconds: 9.0 }),
                at_once(Does::Charges { player: 1, slot: "Ability2".into(), left: 1 }), at_once(Does::Talent { player: 1, talent: "4:2".into(), on: true }),
            ],
            others: vec![Other { player: 6, heroes: vec!["Stitches".into()] }], mirror: Some([40.0, 40.0]), ..one()
        };
        assert_eq!(Scenario::read(&all.write()), Ok(all.clone()));
        assert_eq!(all.lacks(), None);
        let empty = |does: Does| Scenario { steps: vec![at_once(does)], ..all.clone() }.lacks().unwrap();
        assert!(empty(Does::Effect { player: 1, name: String::new(), how: How::Put, by: 0, seconds: 0.0 }).contains("эффект") && empty(Does::Talent { player: 1, talent: String::new(), on: true }).contains("талант"));
        let alone = Scenario { goals: vec![Goal::Spare { player: 0, amount: 900.0 }], missions: Vec::new(), seconds: 0, ..one() };
        assert_eq!(alone.lacks(), Some(NO_TIME));
        assert_eq!(Scenario { seconds: 20, ..alone }.lacks(), None);
        // it was 7.1 that wrote the units without a spread
        assert!(!one().write().contains("\"spread\": 0"));
    }
    /// Alpha 7.1 knows nothing of what came after it and says so, and can read whatever has none of it.
    #[test]
    fn what_an_older_client_can_read() {
        let version = |one: Scenario| serde_json::from_str::<Value>(&one.write()).unwrap()["version"].as_u64();
        let old = Scenario { steps: Vec::new(), missions: Vec::new(), plan: Plan::default(), place: vec!["hero 1 Jaina 10 30 10".into()], title: "\"spread\": 2".into(), ..one() };
        assert_eq!(version(old.clone()), Some(1));
        assert_eq!(version(Scenario { mirror: Some([1.0, 2.0]), ..old.clone() }), Some(2));
        assert_eq!(version(Scenario { goals: vec![Goal::Deal { player: 0, amount: 5.0 }], ..old.clone() }), Some(2));
        assert_eq!(version(Scenario { place: vec!["hero 1 Jaina 10 30 10".into(), "cooldown 0 Abil/X 3".into()], ..old }), Some(2));
    }
    #[test]
    fn what_cannot_be_read_is_not_written() {
        let file = std::env::temp_dir().join(format!("tank-field-keep-{}.{ENDING}", std::process::id()));
        std::fs::write(&file, "before").unwrap();
        let mut bad = one();
        bad.place.push("order 5 - 0 none".into());
        let why = keep(&bad, Some(&file)).unwrap_err();
        assert!(why.starts_with("Сценарий не сохранён: ") && why.contains("order 5"), "{why}");
        // a number that is none becomes null in the file
        let why = keep(&Scenario { healthy: vec![(1, f32::NAN)], ..one() }, Some(&file)).unwrap_err();
        assert!(why.starts_with("Сценарий не сохранён: "), "{why}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
        std::fs::remove_file(&file).unwrap();
        assert!(Scenario::read(&Scenario { you: 0, ..one() }.write()).unwrap_err().contains("назван игрок"));
    }
    #[test]
    fn the_heroes_and_one_less() {
        assert_eq!(one().heroes(), (vec![1, 6], 2));
        assert_eq!(one().places(), vec![(1, [20.5, 30.0], 90.0), (6, [25.0, 30.0], 180.0)]);
        let left = one().without(&[6]);
        assert_eq!(left.place, ["look 1 - -", "hero 1 Jaina 20 30 10 1:1,4:2", "move 0 20.5 30 90", "vitals 0 100 50", "unit Footman 12 4 5", "move 0 4 5 0"]);
        assert!(left.leaders.is_empty());
    }
    #[test]
    fn an_old_task() {
        let old = "tank-field-task 1\ntitle Убить Газлоу\nmap own\nyou 1\nai 6 13\ngoal kill 6\nseconds 8\nabilities 3\nplace\nhero 1 Jaina 20 30 10\nhero 6 Tinker 25 30 10\n";
        let task = Scenario::read(old).unwrap();
        assert_eq!((task.ground.as_str(), task.goals, task.seconds, task.place.len()), ("tank-field", vec![Goal::Kill { player: 6 }], 8, 2));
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
