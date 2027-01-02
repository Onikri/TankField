//! The trainings that are there from the beginning, by what one plays: every one at four levels, on one arena, as often as one likes. Each is a plan
//! (plan.rs) with habits (habit.rs), so the builder opens it like any other scenario. Beside it stands how a model pupil plays it: with that habit
//! alone, on the pupil's own hero, it is won at every level, and with a pupil who only stands it is lost (tools/trainings/check.py tries both).
use super::habit::{Combo, Habit, Moves, Turn};
use super::plan::{Act, Plan};
use super::scenario::{Does, Goal, Scenario, When, VERSION};
use egui_phosphor::regular as icons;
use hots_play::play::live::{line, Command};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Basics,
    Solo,
    Tank,
    Carry,
    Healer,
    Maps,
}
impl Role {
    /// The colour of its cards, in degrees.
    pub fn hue(self) -> u32 {
        match self {
            Self::Basics => 258,
            Self::Solo => 34,
            Self::Tank => 208,
            Self::Carry => 356,
            Self::Healer => 146,
            Self::Maps => 182,
        }
    }
}
pub const ROLES: [(Role, &str, &str, &str); 6] = [
    (Role::Basics, icons::PERSON_SIMPLE_RUN, "Основы", "Уклонение, точность, движение. Нужно всем"),
    (Role::Solo, icons::ROAD_HORIZON, "Соло-линия", "Линия под давлением, размен, выход из-под ганга"),
    (Role::Tank, icons::SHIELD, "Танк", "Закрыть собой, поймать, удержать точку"),
    (Role::Carry, icons::CROSSHAIR, "Керри", "Кайт, смена целей, урон без ошибок"),
    (Role::Healer, icons::FIRST_AID_KIT, "Хилер", "Кого лечить, где стоять, как не попасться"),
    (Role::Maps, icons::MAP_TRIFOLD, "На картах игры", "Ситуации на обычных картах с их событиями"),
];
pub struct Training {
    /// Its results are kept under this name and the level's number.
    pub id: &'static str,
    pub role: Role,
    pub title: &'static str,
    /// What is to be done, in a line.
    pub text: &'static str,
    /// What one learns to look at.
    pub tip: &'static str,
    /// Heroes it is made for; the first is taken if the pupil does not choose. Any other one can be taken as well.
    pub heroes: &'static [&'static str],
    make: fn(&str, usize) -> Made,
}
struct Made {
    scenario: Scenario,
    model: String,
}
impl Training {
    pub fn scenario(&self, hero: &str, level: usize) -> Scenario {
        let made = self.without_its_land(hero, level);
        let land = if made.ground == ground() { land().clone() } else { BTreeMap::new() };
        Scenario { land, ..made }
    }
    /// Who stands where and what happens: enough for a card, and quick.
    pub fn without_its_land(&self, hero: &str, level: usize) -> Scenario {
        let made = (self.make)(hero, level.min(3)).scenario;
        Scenario { version: VERSION, title: self.title.into(), note: format!("{}\n{}", self.text, self.tip), ..made }
    }
    /// How the model pupil plays it: the line of a habit.
    pub fn model(&self, hero: &str, level: usize) -> String {
        (self.make)(hero, level.min(3)).model
    }
    pub fn of(id: &str) -> Option<&'static Self> {
        ALL.iter().find(|one| one.id == id)
    }
    /// Under which name the result of a level is kept.
    pub fn result_of(&self, level: usize) -> String {
        format!("{}#{level}", self.id)
    }
}
/// The name a result has, taken apart again.
pub fn of_a_result(name: &str) -> Option<(&'static Training, usize)> {
    let (id, level) = name.split_once('#')?;
    Some((Training::of(id)?, level.parse().ok().filter(|level| *level < 4)?))
}

// ---- the ground
/// The middle of the arena; one plays 32 cells to either side of it and 20 up and down (native/hots-map-project/examples/drill_arena.rs).
const MIDDLE: [f32; 2] = [80.0, 68.0];
const LAND: &[u8] = include_bytes!("arena.json.gz");
/// The files of the arena's map, as a scenario carries them.
pub(super) fn land() -> &'static BTreeMap<String, Value> {
    static LAND_OF: OnceLock<BTreeMap<String, Value>> = OnceLock::new();
    LAND_OF.get_or_init(|| {
        use std::io::Read;
        let mut text = String::new();
        let read = flate2::read::GzDecoder::new(LAND).read_to_string(&mut text);
        read.ok().and_then(|_| serde_json::from_str(&text).ok()).unwrap_or_default()
    })
}
pub(super) fn ground() -> String {
    static GROUND: OnceLock<String> = OnceLock::new();
    GROUND.get_or_init(|| land().get("карта.json").and_then(|card| card["ground"].as_str()).unwrap_or("tank-field").to_owned()).clone()
}
pub fn is_the_arena(of: &str) -> bool {
    of == ground()
}
pub(super) fn at(x: f32, y: f32) -> [f32; 2] {
    [MIDDLE[0] + x, MIDDLE[1] + y]
}
pub(super) const HERO_LEVEL: u8 = 10;
fn stand(player: u8, hero: &str, at: [f32; 2], facing: f32, level: u8) -> Vec<String> {
    [
        Command::Look { player, skin: String::new(), mount: String::new() },
        Command::Hero { player, hero: hero.to_owned(), at, level, talents: Vec::new() },
        Command::Move { unit: 0, at, facing },
    ].iter().map(line).collect()
}
/// Who stands where at the beginning: player, hero, place from the middle, level.
fn on_the_arena(all: &[(u8, &str, [f32; 2], u8)]) -> Scenario {
    let place = all.iter().flat_map(|(player, hero, [x, y], level)| stand(*player, hero, at(*x, *y), if *player <= 5 { 0.0 } else { 180.0 }, *level)).collect();
    Scenario { ground: ground(), you: 1, place, ..Scenario::default() }
}

// ---- what plans are made of
fn combo(at: u8, every: f32, aim: f32, range: f32, steps: &[&str]) -> Combo {
    Combo { at, every, aim, range, least: 0.0, steps: steps.iter().map(|step| (*step).to_owned()).collect() }
}
fn behave(player: u8, habit: Habit) -> Act {
    Act::Do { does: Does::Behave { player, habit } }
}
fn task(title: &str, goals: Vec<Goal>, seconds: u32) -> Act {
    Act::Task { title: title.into(), goals, seconds }
}
fn say(text: &str) -> Act {
    Act::Do { does: Does::Say { text: text.into(), seconds: 3.0 } }
}
/// All the deeds at once, then the task, then it is won.
fn simple(deeds: Vec<Act>, what: Act) -> Plan {
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    deeds.into_iter().for_each(|deed| drop(plan.then(start, 0, deed)));
    let task = plan.then(start, 0, what);
    plan.then(task, 0, Act::Win);
    super::plan_view::lay_out(&mut plan);
    plan
}
const ALL_OF_IT: [f32; 3] = [MIDDLE[0], MIDDLE[1], 18.0];
fn of<T: Copy>(level: usize, all: [T; 4]) -> T {
    all[level]
}

pub const ALL: &[Training] = &[
    Training {
        id: "hook", role: Role::Basics, title: "Увернись от крюка", text: "Стежок держит дистанцию и бросает крюк снова и снова. Увернитесь от восьми.",
        tip: "Не идите по прямой: меняйте направление в момент замаха, а не после него.", heroes: &["Jaina", "Raynor", "LiLi", "DemonHunter"], make: hook,
    },
    Training {
        id: "foghook", role: Role::Basics, title: "Крюк из тумана", text: "Стежок прячется в темноте, выходит на самый край обзора, бросает крюк с предельной дистанции и снова уходит. Увернитесь от восьми.",
        tip: "Не ждите, пока увидите его: всё время меняйте направление, чтобы ваш следующий шаг нельзя было угадать. Крюк с такой дистанции летит треть секунды, и шага поперёк хватает.", heroes: &["Jaina", "Raynor", "LiLi", "DemonHunter"], make: foghook,
    },
    Training {
        id: "alarak", role: Role::Basics, title: "Прокаст Аларака", text: "Аларак притягивает к себе, вешает молчание и бьёт молнией. Попадайте в него способностями и не давайте себя поймать.",
        tip: "Телекинез срабатывает мгновенно, увернуться от него нельзя. Спасает дистанция: ближе восьми клеток не подходите.", heroes: &["Raynor", "Jaina", "DemonHunter", "Wizard"], make: alarak,
    },
    Training {
        id: "kelthuzad", role: Role::Basics, title: "Цепи Кел'Тузада", text: "Поймав цепями, Кел'Тузад ставит шип, второй цепью стягивает вас к нему, а сверху кладёт звезду и разложение. Уворачивайтесь.",
        tip: "Уворачивайтесь от первых цепей: без них остального прокаста не будет. Поймали, значит отходите дальше от шипа. Здоровье возвращается само.", heroes: &["Jaina", "DemonHunter", "Uther", "Muradin"], make: kelthuzad,
    },
    Training {
        id: "aim", role: Role::Basics, title: "Точная рука", text: "Враг ходит случайно и уклоняется. Попадайте в него способностями.",
        tip: "Цельтесь не в героя, а туда, где он будет, когда снаряд долетит.", heroes: &["Jaina", "KelThuzad", "Wizard", "Stitches"], make: aim,
    },
    Training {
        id: "path", role: Role::Basics, title: "Маршрут под огнём", text: "Пройдите отмеченные точки одну за другой, пока Хандзо стреляет вам вслед.",
        tip: "Идите не прямо к точке, а дугой: стрела летит туда, куда вы шли секунду назад.", heroes: &["Raynor", "Muradin", "Uther", "Jaina"], make: path,
    },
    Training {
        id: "rain", role: Role::Basics, title: "Дождь способностей", text: "Трое бросают в вас способности с разных сторон. Продержитесь, пропустив как можно меньше.",
        tip: "Смотрите на землю и снаряды, а не на героев. Держитесь там, где есть куда шагнуть.", heroes: &["Jaina", "Raynor", "Uther", "Muradin"], make: rain,
    },
    Training {
        id: "lane", role: Role::Solo, title: "Линия под давлением", text: "Волны идут одна за другой, а вражеский герой мешает. Ваша волна слабее. Уничтожьте чужие, перед каждой здоровье возвращается.",
        tip: "Сначала стрелки, потом герой. Отходите, когда противник готовит способность.", heroes: &["Thrall", "Barbarian", "Malthael", "Raynor"], make: lane,
    },
    Training {
        id: "trade", role: Role::Solo, title: "Размен один на один", text: "Победите соперника раньше, чем он победит вас.",
        tip: "Бейте, пока его способности на откате, и отходите, пока на откате ваши.", heroes: &["Thrall", "Barbarian", "Illidan", "Raynor"], make: trade,
    },
    Training {
        id: "gank", role: Role::Solo, title: "Уйти от ганга", text: "Двое выходят с разных сторон, каждый раз с других. Дойдите до безопасной зоны.",
        tip: "Первые полсекунды решают всё. Идите к выходу сразу, а не после первого удара.", heroes: &["Thrall", "Barbarian", "Raynor", "Muradin"], make: gank,
    },
    Training {
        id: "poke", role: Role::Solo, title: "Короткий размен", text: "Попадайте способностями по сопернику и не давайте попасть в ответ.",
        tip: "Подошли, ударили, отошли. Самое безопасное время сразу после его промаха.", heroes: &["Thrall", "Barbarian", "Jaina", "Raynor"], make: poke,
    },
    Training {
        id: "bodyblock", role: Role::Tank, title: "Закрой собой", text: "Стежок целится крюком в вашего керри. Встаньте на пути крюка восемь раз.",
        tip: "Держитесь ближе к керри, а не к Стежку: рядом с ним линия крюка почти не смещается.", heroes: &["Muradin", "Crusader", "Diablo", "Arthas"], make: bodyblock,
    },
    Training {
        id: "engage", role: Role::Tank, title: "Поймай цель", text: "Маг ходит за линией и уклоняется. Поймайте его крюком или оглушением.",
        tip: "Ждите, пока он сам пойдёт по прямой или начнёт каст. Не бросайте в стоящего у стены.", heroes: &["Stitches", "Muradin", "L90ETC", "Garrosh"], make: engage,
    },
    Training {
        id: "point", role: Role::Tank, title: "Удержи точку", text: "Двое выбивают вас с точки. Стойте в круге и не умирайте.",
        tip: "Круг важнее урона: уворачивайтесь внутри него, не выходя за край.", heroes: &["Muradin", "Crusader", "Diablo", "Arthas"], make: point,
    },
    Training {
        id: "peel", role: Role::Tank, title: "Сними врага с керри", text: "Иллидан бросается на вашего керри. Оглушайте, бейте, перекрывайте путь. Кнопки возвращаются каждые 4 секунды.",
        tip: "Оглушение берегите на момент, когда он уже рядом с керри, а не когда бежит.", heroes: &["Muradin", "Crusader", "Diablo", "Arthas"], make: peel,
    },
    Training {
        id: "kite", role: Role::Carry, title: "Кайт ближнего бойца", text: "Мясник бежит за вами и лишь иногда переводит дух. Убейте его и останьтесь живы.",
        tip: "Выстрел, шаг, выстрел, шаг. Отходите только между выстрелами, не во время замаха.", heroes: &["Raynor", "DemonHunter", "Jaina", "Falstad"], make: kite,
    },
    Training {
        id: "stutter", role: Role::Carry, title: "Шаг-выстрел от Вариана", text: "Вариан бежит за вами и бьёт в ближнем бою, его рывок Q не используется. Уходите, стреляя на ходу. Считается урон, потерянный из-за перемещения.",
        tip: "Выстрел, шаг, выстрел: приказ идти давайте сразу после выстрела, а следующую атаку, как только оружие готово.", heroes: &["DemonHunter", "Fenix", "Raynor"], make: stutter,
    },
    Training {
        id: "targets", role: Role::Carry, title: "Быстрая смена целей", text: "Враги появляются в случайных местах. Убивайте каждого, пока не вышло время.",
        tip: "Начинайте движение к следующему ещё до того, как упал предыдущий.", heroes: &["Raynor", "DemonHunter", "Falstad", "Jaina"], make: targets,
    },
    Training {
        id: "underfire", role: Role::Carry, title: "Урон под огнём", text: "Попадайте способностями по цели, пока Кел'Тузад целится в вас.",
        tip: "Кастуйте сразу после его цепей: у вас есть пара секунд до следующих.", heroes: &["Jaina", "Wizard", "DemonHunter", "Kaelthas"], make: underfire,
    },
    Training {
        id: "finish", role: Role::Carry, title: "Добей убегающего", text: "Раненый враг бежит к своим. Догоните и добейте, пока он не ушёл, несколько раз подряд.",
        tip: "Способность кидайте с упреждением по пути отхода, а выстрелы делайте между шагами.", heroes: &["Raynor", "DemonHunter", "Falstad", "Jaina"], make: finish,
    },
    Training {
        id: "triage", role: Role::Healer, title: "Двое раненых", text: "Враг внезапно меняет цель. Не дайте умереть ни одному. Кнопки возвращаются каждые 4 секунды.",
        tip: "Лечите того, кто быстрее теряет здоровье, а не того, у кого его сейчас меньше.", heroes: &["Uther", "Rehgar", "LiLi", "Malfurion"], make: triage,
    },
    Training {
        id: "safeheal", role: Role::Healer, title: "Лечи и не попадайся", text: "Союзник дерётся, а Стежок ищет вас крюком. Кнопки возвращаются каждые 4 секунды.",
        tip: "Подошли, вылечили, отошли. Дольше секунды на линии крюка не стойте.", heroes: &["Uther", "Rehgar", "LiLi", "Malfurion"], make: safeheal,
    },
    Training {
        id: "burst", role: Role::Healer, title: "Между прокастами", text: "По союзнику прилетает связка за связкой. Верните ему здоровье до следующей.",
        tip: "Лечите сразу после связки. Оставьте одну способность на случай второй подряд.", heroes: &["Uther", "Rehgar", "LiLi", "Malfurion"], make: burst,
    },
    Training {
        id: "follow", role: Role::Healer, title: "Рядом, но не под ударом", text: "Союзник ходит по арене. Держитесь на расстоянии лечения, пока Кел'Тузад целится в вас.",
        tip: "Стойте за союзником, с дальней от врага стороны, и двигайтесь вместе с ним.", heroes: &["Uther", "Rehgar", "LiLi", "Malfurion"], make: follow,
    },
    Training {
        id: "clash", role: Role::Maps, title: "Бой на тридцатой секунде", text: "Обычная линия с волнами. На тридцатой секунде враги сходятся на вас. Переживите бой и убейте одного.",
        tip: "Считайте время вслух: к двадцать пятой секунде вы уже должны стоять у своих ворот.", heroes: &["Raynor", "Thrall", "Jaina", "Muradin"], make: clash,
    },
];

// ---- the basics
fn hook(hero: &str, level: usize) -> Made {
    let two = level >= 2;
    let mut all = vec![(1, hero, [-10.0, 0.0], HERO_LEVEL), (6, "Stitches", [4.0, 0.0], HERO_LEVEL)];
    if two {
        all.push((7, "Stitches", [-4.0, 14.0], HERO_LEVEL));
    }
    let habit = |delay: f32| Habit { moves: Moves::Keep { of: 1, near: 9.5, far: 11.0 }, leash: Some(ALL_OF_IT), combos: vec![combo(1, of(level, [4.0, 3.2, 4.2, 3.4]) + delay, of(level, [45.0, 75.0, 85.0, 100.0]), 12.0, &["Ability1"])], ..Habit::default() };
    let deeds = std::iter::once(behave(6, habit(0.0))).chain(two.then(|| behave(7, habit(0.7)))).collect();
    let plan = simple(deeds, task("Уворачивайтесь", vec![Goal::Dodge { player: 0, count: 8 }], 0));
    Made { scenario: Scenario { plan, hits: of(level, [5, 5, 5, 4]), ..on_the_arena(&all) }, model: format!("strafe 0; leash {} {} 14; dodge 100 2", MIDDLE[0] - 6.0, MIDDLE[1]) }
}
/// Out of the pupil's sight, which is 12 cells (`StormBasicHeroicUnit`, Sight), and as far as the hook goes: 12 cells and the edge of whom it meets.
fn foghook(hero: &str, level: usize) -> Made {
    const FAR: [f32; 2] = [12.1, 12.7];
    let two = level >= 2;
    let mut all = vec![(1, hero, [-6.0, 0.0], HERO_LEVEL), (6, "Stitches", [7.0, 0.0], HERO_LEVEL)];
    if two {
        all.push((7, "Stitches", [-14.0, 11.0], HERO_LEVEL));
    }
    // on the leash he goes around when he comes to the edge: with a wall behind him he would never get far enough away to throw again
    let hides = Habit { moves: Moves::Keep { of: 1, near: 15.0, far: 17.0 }, leash: Some(ALL_OF_IT), ..Habit::default() };
    // the first throw comes half of its time after he has come out, the second would come when he has gone again
    let throws = Combo { least: FAR[0] - 0.6, ..combo(1, 2.0, of(level, [45.0, 75.0, 85.0, 100.0]), 13.0, &["Ability1"]) };
    let comes = Habit { moves: Moves::Keep { of: 1, near: FAR[0], far: FAR[1] }, leash: Some(ALL_OF_IT), combos: vec![throws], ..Habit::default() };
    let mut plan = simple(vec![], task("Уворачивайтесь", vec![Goal::Dodge { player: 0, count: 8 }], 0));
    let start = plan.nodes[0].id;
    // never at the same beat: three waits after one another, others for the second one
    let waits = [[1.0, 2.6, 1.7], [2.2, 1.2, 3.0]];
    for (player, waits) in [6, 7].into_iter().zip(waits).take(all.len() - 1) {
        let (mut last, mut first) = (start, None);
        for wait in waits {
            let hid = plan.then(last, 0, behave(player, hides.clone()));
            first = first.or(Some(hid));
            let waited = plan.then(hid, 0, Act::Wait { when: When::Time { seconds: wait * of(level, [1.3, 1.0, 1.3, 0.9]) } });
            let out = plan.then(waited, 0, behave(player, comes.clone()));
            // long enough to come, to throw and to see whom it has met
            last = plan.then(out, 0, Act::Wait { when: When::Time { seconds: 2.4 } });
        }
        first.into_iter().for_each(|first| plan.link(last, 0, first));
    }
    super::plan_view::lay_out(&mut plan);
    Made { scenario: Scenario { plan, fog: true, hits: of(level, [8, 7, 6, 5]), ..on_the_arena(&all) }, model: format!("strafe 0; leash {} {} 10; dodge 100 2", MIDDLE[0] - 4.0, MIDDLE[1]) }
}
fn alarak(hero: &str, level: usize) -> Made {
    // his telekinesis has no time to it (AlarakTelekinesis: no CastIntroTime), so nobody steps out of it: what keeps one from it is the distance
    let habit = Habit {
        moves: Moves::Keep { of: 1, near: 3.0, far: 5.5 }, leash: Some([MIDDLE[0] + 4.0, MIDDLE[1], of(level, [5.0, 6.0, 7.0, 8.0])]),
        combos: vec![combo(1, of(level, [6.0, 5.0, 4.2, 3.4]), of(level, [35.0, 60.0, 80.0, 100.0]), 7.5, &["Ability2", "hit", "wait0.25", "Ability1", "Ability3@unit"])], ..Habit::default()
    };
    let mut plan = simple(vec![behave(6, habit)], task("Бейте с дистанции", vec![Goal::Land { player: 6, count: of(level, [6, 8, 9, 10]) }], of(level, [80, 75, 70, 65])));
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 4.0);
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 3.0);
    Made {
        scenario: Scenario { plan, hits: of(level, [9, 9, 6, 6]), ..on_the_arena(&[(1, hero, [-9.0, 0.0], HERO_LEVEL), (6, "Alarak", [4.0, 0.0], HERO_LEVEL)]) },
        model: format!("keep 6 8.5 9.8; leash {} {} 17; cast 6 1.2 100 11 {}; fresh 0", MIDDLE[0], MIDDLE[1], throws(hero).join(" ")),
    }
}
fn kelthuzad(hero: &str, level: usize) -> Made {
    let habit = Habit { moves: Moves::Keep { of: 1, near: 8.0, far: 10.0 }, leash: Some(ALL_OF_IT), combos: vec![
        combo(1, of(level, [12.0, 10.0, 7.0, 6.0]), of(level, [40.0, 65.0, 85.0, 100.0]), 12.0, &["Ability3", "hit", "Trait@between", "wait1.1", "Ability3@other", "Ability2@again", "Ability1@again"]),
        combo(1, of(level, [5.5, 5.0, 4.4, 3.8]), of(level, [40.0, 65.0, 85.0, 100.0]), 10.0, &["Ability2", "wait0.4", "Ability1"]),
    ], ..Habit::default() };
    let mut plan = simple(vec![behave(6, habit)], task("Уворачивайтесь", vec![Goal::Dodge { player: 6, count: of(level, [6, 7, 10, 10]) }], 0));
    // a whole combo takes a third of a life: caught twice he is not to be dead yet
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 1, life: 100.0, energy: 100.0 } }, of(level, [6.0, 7.0, 8.0, 9.0]));
    let mut scenario = Scenario { plan, hits: of(level, [22, 22, 18, 16]), ..on_the_arena(&[(1, hero, [-10.0, 0.0], HERO_LEVEL), (6, "KelThuzad", [4.0, 0.0], HERO_LEVEL)]) };
    // half his quest: the spike is there, the greater power of the spells is not
    scenario.place.push("stacks 6 KelThuzadMasterOfTheColdDarkToken 15".into());
    Made { scenario, model: format!("keep 6 10.5 13; leash {} {} 17; dodge 100 1", MIDDLE[0], MIDDLE[1]) }
}
/// The arena with nobody but the pupil and one enemy on it: what an own scenario begins with.
pub fn blank() -> Scenario {
    let plan = simple(vec![behave(6, Habit { moves: Moves::Wander { zone: [MIDDLE[0] + 8.0, MIDDLE[1], 6.0] }, ..Habit::default() })], task("Победите врага", vec![Goal::Kill { player: 6 }], 0));
    Scenario { version: VERSION, title: "Новая тренировка".into(), land: land().clone(), plan, by_level: true, ..on_the_arena(&[(1, "Raynor", [-8.0, 0.0], HERO_LEVEL), (6, "Stitches", [8.0, 0.0], HERO_LEVEL)]) }
}
/// How a hero throws all he has at an enemy.
fn throws(hero: &str) -> &'static [&'static str] {
    match hero {
        "KelThuzad" => &["Ability2"],
        _ => &["Ability1"],
    }
}
fn aim(hero: &str, level: usize) -> Made {
    let habit = Habit { moves: Moves::Wander { zone: [MIDDLE[0], MIDDLE[1], of(level, [6.0, 8.0, 9.0, 10.0])] }, dodge: of(level, [0.0, 25.0, 45.0, 60.0]), react: of(level, [500.0, 420.0, 340.0, 280.0]), ..Habit::default() };
    let healed = Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } };
    let mut plan = simple(vec![behave(6, habit)], task("Попадайте", vec![Goal::Land { player: 6, count: of(level, [6, 7, 8, 8]) }], of(level, [90, 90, 80, 75])));
    ever_healed(&mut plan, healed, 4.0);
    // one is here to aim, not to wait
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 3.0);
    Made { scenario: Scenario { plan, medals: [30.0, 50.0], ..on_the_arena(&[(1, hero, [-9.0, 0.0], HERO_LEVEL), (6, "Raynor", [0.0, 0.0], 20)]) }, model: format!("keep 6 4 7; cast 6 1.2 100 10 {}; fresh 0", throws(hero).join(" ")) }
}
/// A target that is not to die: a ring beside the rest that heals it.
fn ever_healed(plan: &mut Plan, heals: Act, every: f32) {
    let start = plan.nodes.iter().find(|node| node.what == Act::Start).map_or(1, |node| node.id);
    let wait = plan.then(start, 0, Act::Wait { when: When::Time { seconds: every } });
    let heal = plan.then(wait, 0, heals);
    plan.link(heal, 0, wait);
    super::plan_view::lay_out(plan);
}

/// One zone after another, wherever chance puts the next.
fn path(hero: &str, level: usize) -> Made {
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    let shoots = Habit { moves: Moves::Keep { of: 1, near: 8.0, far: 10.5 }, leash: Some(ALL_OF_IT), combos: vec![combo(1, of(level, [4.0, 3.2, 2.6, 2.0]), of(level, [35.0, 60.0, 80.0, 95.0]), 12.0, &["Ability1"])], ..Habit::default() };
    plan.then(start, 0, behave(6, shoots));
    let ring = plan.then(start, 0, Act::Repeat { times: of(level, [6, 7, 8, 9]) });
    let chance = plan.then(ring, 0, Act::Chance);
    for [x, y] in [[-14.0, -10.0], [14.0, -10.0], [-16.0, 2.0], [16.0, 2.0], [0.0, -13.0], [0.0, -1.0]] {
        let [x, y] = at(x, y);
        // across the whole arena it is 32 cells, some 4.4 a second
        let there = plan.then(chance, 0, task("Дойдите до точки", vec![Goal::Reach { zone: [x, y, 2.5] }], of(level, [14, 12, 11, 10])));
        plan.link(there, 0, ring);
    }
    plan.then(ring, 1, Act::Win);
    super::plan_view::lay_out(&mut plan);
    // as in the rain below: the hits are counted, not the life
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 1, life: 100.0, energy: 100.0 } }, 10.0);
    Made { scenario: Scenario { plan, hits: of(level, [4, 4, 5, 10]), ..on_the_arena(&[(1, hero, [0.0, -6.0], HERO_LEVEL), (6, "Hanzo", [0.0, 13.0], HERO_LEVEL)]) }, model: "zone dodge".into() }
}
fn rain(hero: &str, level: usize) -> Made {
    let casts = |player: u8, every: f32, far: f32, steps: &[&str]| behave(player, Habit { moves: Moves::Keep { of: 1, near: 8.0, far: 10.5 }, leash: Some(ALL_OF_IT), combos: vec![combo(1, every * of(level, [1.6, 1.25, 1.0, 0.8]), of(level, [30.0, 55.0, 75.0, 95.0]), far, steps)], ..Habit::default() });
    let long = of(level, [30, 35, 40, 45]);
    let mut plan = simple(vec![casts(6, 4.5, 11.5, &["Ability1"]), casts(7, 5.5, 12.0, &["Ability3"]), casts(8, 5.0, 12.0, &["Ability1"])], task("Продержитесь", vec![Goal::Survive], long));
    // the hits are counted, not the life: one who is as frail as Jaina is not to fall before they are used up
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 1, life: 100.0, energy: 100.0 } }, 10.0);
    Made { scenario: Scenario { plan, hits: of(level, [6, 7, 9, 11]), ..on_the_arena(&[(1, hero, [0.0, 0.0], HERO_LEVEL), (6, "Jaina", [10.0, 6.0], 5), (7, "KelThuzad", [-10.0, 6.0], 5), (8, "Hanzo", [0.0, -11.0], 5)]) }, model: format!("strafe 0; leash {} {} 9; dodge 100 1", MIDDLE[0], MIDDLE[1]) }
}

// ---- the solo lane
fn poke(hero: &str, level: usize) -> Made {
    let habit = Habit { moves: Moves::Keep { of: 1, near: 5.0, far: 8.0 }, leash: Some([MIDDLE[0] + 6.0, MIDDLE[1], 12.0]), dodge: of(level, [0.0, 20.0, 40.0, 55.0]), react: of(level, [500.0, 420.0, 340.0, 280.0]), combos: vec![combo(1, of(level, [6.0, 5.0, 4.5, 4.0]), of(level, [35.0, 60.0, 80.0, 95.0]), 10.0, &["Ability1"])], ..Habit::default() };
    let mut plan = simple(vec![behave(6, habit)], task("Попадите по сопернику", vec![Goal::Land { player: 6, count: of(level, [4, 5, 6, 6]) }], 0));
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 4.0);
    Made { scenario: Scenario { plan, hits: of(level, [6, 6, 7, 8]), medals: [35.0, 60.0], ..on_the_arena(&[(1, hero, [-8.0, 0.0], HERO_LEVEL), (6, "Jaina", [6.0, 0.0], HERO_LEVEL)]) }, model: format!("keep 6 2 6; dodge 100 1; cast 6 1.5 100 8 {}; fresh 0", throws(hero).join(" ")) }
}
fn lane(hero: &str, level: usize) -> Made {
    let (waves, many) = (of(level, [3, 3, 4, 4]), of(level, [4, 4, 4, 5]));
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    let pokes = Habit { moves: Moves::Keep { of: 1, near: 7.0, far: 9.0 }, leash: Some([MIDDLE[0] + 6.0, MIDDLE[1], 12.0]), dodge: of(level, [0.0, 0.0, 30.0, 60.0]), combos: vec![combo(1, of(level, [8.0, 6.5, 6.0, 5.0]), of(level, [30.0, 55.0, 75.0, 95.0]), 10.0, &["Ability1"])], ..Habit::default() };
    plan.then(start, 0, behave(6, pokes));
    let ring = plan.then(start, 0, Act::Repeat { times: waves });
    let kind = |name: &str| name.to_owned();
    // each wave is met whole again, as after the fountain
    plan.then(ring, 0, Act::Do { does: Does::Refresh { player: 1 } });
    // the pupil's own wave meets the other one, as on a real lane; it is the smaller of the two
    for (name, count, far) in [("FootmanMinion", of(level, [3, 3, 4, 4]), -20.0), ("RangedMinion", 1, -23.0)] {
        plan.then(ring, 0, Act::Do { does: Does::Units { kind: kind(name), player: 11, count, at: at(far, 0.0), attack: Some(at(24.0, 0.0)), spread: 0.0 } });
    }
    let comes = plan.then(ring, 0, Act::Do { does: Does::Units { kind: kind("FootmanMinion"), player: 12, count: many, at: at(20.0, 0.0), attack: Some(at(-24.0, 0.0)), spread: 0.0 } });
    let shoots = plan.then(ring, 0, Act::Do { does: Does::Units { kind: kind("RangedMinion"), player: 12, count: 2, at: at(24.0, 0.0), attack: Some(at(-24.0, 0.0)), spread: 0.0 } });
    let gone = plan.then(comes, 0, task("Уничтожьте волну", vec![Goal::Destroy { kind: kind("FootmanMinion"), players: vec![12] }, Goal::Destroy { kind: kind("RangedMinion"), players: vec![12] }], of(level, [60, 55, 55, 55])));
    drop(shoots);
    plan.link(gone, 0, ring);
    let over = plan.then(ring, 1, Act::Win);
    let _ = over;
    super::plan_view::lay_out(&mut plan);
    Made { scenario: Scenario { plan, hits: of(level, [8, 8, 9, 9]), ..on_the_arena(&[(1, hero, [-14.0, 0.0], HERO_LEVEL), (6, "Jaina", [16.0, 0.0], of(level, [5, 6, 6, 6]))]) }, model: "units".into() }
}
fn trade(hero: &str, level: usize) -> Made {
    // neither the game's own AI nor «Мастер» goes for anybody on a field without lanes: a habit does
    let button = |slot: &'static str, longer: f32| combo(1, of(level, [9.0, 7.0, 5.5, 5.0]) + longer, of(level, [35.0, 60.0, 85.0, 95.0]), 7.0, &[slot]);
    // his cooldowns are true ones: the pupil is to strike while they last
    let fights = Habit { moves: Moves::Chase { of: 1 }, attack: Some(1), leash: Some(ALL_OF_IT), dodge: of(level, [0.0, 15.0, 35.0, 60.0]), react: 400.0, fresh: false, combos: vec![button("Ability1", 0.0), button("Ability2", 1.5), button("Ability3", 3.0)], ..Habit::default() };
    let plan = simple(vec![behave(6, fights)], task("Победите в поединке", vec![Goal::Kill { player: 6 }], 0));
    let other = ["Raynor", "Thrall", "Barbarian", "Illidan"][level];
    Made { scenario: Scenario { plan, ..on_the_arena(&[(1, hero, [-10.0, 0.0], HERO_LEVEL), (6, other, [10.0, 0.0], of(level, [9, 8, 6, 8]))]) }, model: "chase 6; attack 6; dodge 100 1; cast 6 3 100 9 Ability1; cast 6 4 100 6 Ability2; cast 6 5 100 5 Ability3; fresh 0".into() }
}
fn gank(hero: &str, level: usize) -> Made {
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    let ring = plan.then(start, 0, Act::Repeat { times: of(level, [3, 4, 5, 6]) });
    let new = plan.then(ring, 0, Act::Do { does: Does::Bring { player: 1, to: at(0.0, 0.0), spread: 0.0 } });
    let chance = plan.then(new, 0, Act::Chance);
    // so near that their stun and their bolt reach him at the start: from farther away nobody as fast as he is ever comes to throw
    let all = [([7.0, 6.0], [7.0, -6.0], [-24.0, 0.0]), ([-7.0, 6.0], [-7.0, -6.0], [24.0, 0.0]), ([-6.0, 7.0], [6.0, 7.0], [0.0, -16.0]), ([-6.0, -7.0], [6.0, -7.0], [0.0, 16.0])];
    for ([ax, ay], [bx, by], [zx, zy]) in all {
        let one = plan.then(chance, 0, Act::Do { does: Does::Bring { player: 6, to: at(ax, ay), spread: 0.0 } });
        let two = plan.then(one, 0, Act::Do { does: Does::Bring { player: 7, to: at(bx, by), spread: 0.0 } });
        let chase = |player: u8, steps: &[&str], every: f32, range: f32| behave(player, Habit { moves: Moves::Chase { of: 1 }, attack: Some(1), combos: vec![combo(1, every, of(level, [25.0, 50.0, 75.0, 95.0]), range, steps)], ..Habit::default() });
        let hunt = plan.then(two, 0, chase(6, &["Ability1"], of(level, [7.0, 6.0, 5.5, 5.0]), 11.0));
        let hunt = plan.then(hunt, 0, chase(7, &["Ability1"], of(level, [7.0, 6.0, 5.5, 5.0]), 11.0));
        let far = f32::hypot(zx, zy);
        let [x, y] = at(zx, zy);
        // one walks some 4.4 cells a second, and the two stun and slow him on the way
        let out = plan.then(hunt, 0, task("Доберитесь до зоны", vec![Goal::Reach { zone: [x, y, 3.0] }], (far / of(level, [2.2, 2.3, 2.4, 2.5])).ceil() as u32));
        plan.link(out, 0, ring);
    }
    plan.then(ring, 1, Act::Win);
    super::plan_view::lay_out(&mut plan);
    Made { scenario: Scenario { plan, ..on_the_arena(&[(1, hero, [0.0, 0.0], HERO_LEVEL), (6, "Muradin", [9.0, 9.0], HERO_LEVEL), (7, "Jaina", [9.0, -9.0], HERO_LEVEL)]) }, model: "zone dodge".into() }
}

// ---- the tank
fn bodyblock(hero: &str, level: usize) -> Made {
    let throws = Habit { moves: Moves::Box { at: at(6.0, 0.0), size: [4.0, of(level, [5.0, 10.0, 16.0, 22.0])] }, combos: vec![combo(2, of(level, [4.5, 3.8, 3.2, 2.8]), 100.0, 16.0, &["Ability1"])], ..Habit::default() };
    let carry = Habit { moves: if level < 2 { Moves::Stand } else { Moves::Wander { zone: [MIDDLE[0] - 5.0, MIDDLE[1], of(level, [0.0, 0.0, 1.5, 2.5])] } }, attack: Some(6), ..Habit::default() };
    let mut plan = simple(vec![behave(6, throws), behave(2, carry)], task("Закройте керри собой", vec![Goal::Dodge { player: 6, count: 8 }], 0));
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 5.0);
    Made { scenario: Scenario { plan, hits: of(level, [4, 3, 3, 2]), guard: vec![2], ..on_the_arena(&[(1, hero, [-3.0, 0.0], HERO_LEVEL), (2, "DemonHunter", [-5.0, 0.0], HERO_LEVEL), (6, "Stitches", [6.0, 0.0], 20)]) }, model: "guard 2 6 1.6".into() }
}
fn engage(hero: &str, level: usize) -> Made {
    let habit = Habit { moves: Moves::Box { at: at(4.0, 0.0), size: [6.0, of(level, [8.0, 12.0, 14.0, 16.0])] }, dodge: of(level, [0.0, 20.0, 40.0, 55.0]), react: of(level, [500.0, 420.0, 350.0, 300.0]), ..Habit::default() };
    let mut plan = simple(vec![behave(6, habit)], task("Поймайте мага", vec![Goal::Land { player: 6, count: of(level, [4, 5, 5, 6]) }], of(level, [120, 120, 110, 110])));
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 4.0);
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 6.0);
    Made { scenario: Scenario { plan, medals: [40.0, 70.0], ..on_the_arena(&[(1, hero, [-8.0, 0.0], HERO_LEVEL), (6, "Jaina", [4.0, 0.0], 20)]) }, model: format!("keep 6 5 7; cast 6 1.5 100 9 {}; fresh 0", throws(hero).join(" ")) }
}
fn point(hero: &str, level: usize) -> Made {
    let zone = [MIDDLE[0], MIDDLE[1], of(level, [5.5, 5.0, 4.5, 4.0])];
    let shoots = Habit { moves: Moves::Keep { of: 1, near: 5.0, far: 6.5 }, attack: Some(1), ..Habit::default() };
    let waits = Habit { attack: None, ..shoots.clone() };
    let casts = Habit { moves: Moves::Keep { of: 1, near: 7.0, far: 9.0 }, combos: vec![combo(1, of(level, [7.0, 6.0, 5.0, 4.0]), of(level, [30.0, 55.0, 75.0, 90.0]), 11.0, &["Ability1"])], ..Habit::default() };
    let long = of(level, [18.0, 22.0, 25.0, 28.0]);
    let mut plan = simple(vec![behave(7, casts)], task("Стойте в круге", vec![Goal::Hold { zone, seconds: long }], long as u32 + of(level, [16, 14, 12, 10])));
    // without a rest his shots alone kill a tank before the time is over, at any level of his
    runs_and_rests(&mut plan, 6, shoots, waits, of(level, [[1.5, 3.5], [1.5, 3.0], [1.5, 3.0], [1.5, 2.5]]));
    Made { scenario: Scenario { plan, hits: of(level, [5, 5, 4, 4]), ..on_the_arena(&[(1, hero, [-12.0, 0.0], HERO_LEVEL), (6, "Raynor", [8.0, 5.0], of(level, [5, 7, 8, 9])), (7, "Jaina", [9.0, -5.0], of(level, [5, 7, 8, 9]))]) }, model: format!("wander {} {} 2.5; leash {} {} {}; dodge 100 1", zone[0], zone[1], zone[0], zone[1], zone[2] - 0.8) }
}

fn peel(hero: &str, level: usize) -> Made {
    let dives = Habit { moves: Moves::Chase { of: 2 }, attack: Some(2), fresh: false, combos: vec![combo(2, 6.0, 100.0, 9.0, &["Ability1@unit"]), combo(2, 8.0, 100.0, 4.0, &["Ability2"])], ..Habit::default() };
    let shoots = Habit { moves: Moves::Stand, attack: Some(6), ..Habit::default() };
    let mut plan = simple(vec![behave(6, dives), behave(2, shoots)], task("Не дайте убить керри", vec![Goal::Kill { player: 6 }], of(level, [40, 30, 25, 20])));
    // more stuns than in a match: it is the hand that is trained, not the waiting
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 4.0);
    Made { scenario: Scenario { plan, guard: vec![2], medals: [16.0, 25.0], ..on_the_arena(&[(1, hero, [-4.0, 2.0], HERO_LEVEL), (2, "DemonHunter", [-6.0, 0.0], HERO_LEVEL), (6, "Illidan", [9.0, 0.0], of(level, [16, 16, 17, 17]))]) }, model: format!("chase 6; attack 6; cast 6 2 100 7 {}; cast 6 2 100 3 Ability2; fresh 0", throws(hero).join(" ")) }
}

// ---- the carry
fn finish(hero: &str, level: usize) -> Made {
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    let ring = plan.then(start, 0, Act::Repeat { times: of(level, [3, 4, 4, 5]) });
    let me = plan.then(ring, 0, Act::Do { does: Does::Bring { player: 1, to: at(-12.0, 0.0), spread: 0.0 } });
    let chance = plan.then(me, 0, Act::Chance);
    for (from, turn) in [([-7.5, 2.0], [8.0, 12.0]), ([-7.5, -2.0], [8.0, -12.0]), ([-7.0, 0.0], [6.0, 0.0])] {
        let comes = plan.then(chance, 0, Act::Do { does: Does::Bring { player: 6, to: at(from[0], from[1]), spread: 0.0 } });
        let hurt = plan.then(comes, 0, Act::Do { does: Does::Vitals { player: 6, life: of(level, [14.0, 16.0, 17.0, 20.0]), energy: 100.0 } });
        let away = Habit { moves: Moves::Route { points: vec![at(turn[0], turn[1]), at(27.0, 0.0)], turn: Turn::Once }, dodge: of(level, [0.0, 0.0, 30.0, 50.0]), react: 350.0, ..Habit::default() };
        let runs = plan.then(hurt, 0, behave(6, away));
        let gone = plan.then(runs, 0, task("Добейте раненого", vec![Goal::Kill { player: 6 }], of(level, [16, 15, 14, 14])));
        plan.link(gone, 0, ring);
    }
    plan.then(ring, 1, Act::Win);
    super::plan_view::lay_out(&mut plan);
    Made { scenario: Scenario { plan, ..on_the_arena(&[(1, hero, [-12.0, 0.0], HERO_LEVEL), (6, "Raynor", [-5.0, 0.0], HERO_LEVEL)]) }, model: format!("chase 6; attack 6; cast 6 2 100 9 {}; fresh 0", throws(hero).join(" ")) }
}
/// He is as fast as the pupil: without a rest now and then nobody would ever get away. So many seconds of the one, then of the other, again and again.
fn runs_and_rests(plan: &mut Plan, player: u8, runs: Habit, rests: Habit, seconds: [f32; 2]) {
    let start = plan.nodes[0].id;
    let runs = plan.then(start, 0, behave(player, runs));
    let tired = plan.then(runs, 0, Act::Wait { when: When::Time { seconds: seconds[0] } });
    let stands = plan.then(tired, 0, behave(player, rests));
    let again = plan.then(stands, 0, Act::Wait { when: When::Time { seconds: seconds[1] } });
    plan.link(again, 0, runs);
    super::plan_view::lay_out(plan);
}
fn kite(hero: &str, level: usize) -> Made {
    let chases = Habit { moves: Moves::Chase { of: 1 }, attack: Some(1), combos: vec![combo(1, of(level, [9.0, 8.0, 7.0, 6.0]), of(level, [35.0, 60.0, 80.0, 95.0]), 9.0, &["Ability1"])], ..Habit::default() };
    let rests = Habit { moves: Moves::Stand, attack: Some(1), ..Habit::default() };
    let mut plan = simple(vec![], task("Убейте Мясника", vec![Goal::Kill { player: 6 }], of(level, [75, 75, 70, 70])));
    runs_and_rests(&mut plan, 6, chases, rests, of(level, [[2.0, 2.6], [2.4, 2.4], [2.6, 2.2], [2.8, 2.2]]));
    Made { scenario: Scenario { plan, medals: [25.0, 40.0], ..on_the_arena(&[(1, hero, [-10.0, 0.0], HERO_LEVEL), (6, "Butcher", [6.0, 0.0], of(level, [10, 10, 10, 9]))]) }, model: format!("flee 6 6; leash {} {} 18; attack 6; cast 6 3 100 9 {}; fresh 0", MIDDLE[0], MIDDLE[1], throws(hero).join(" ")) }
}
/// He only walks after the pupil and strikes; from the second level on he also uses his leap to an enemy (VarianCharge, E: 5 cells, 12 seconds).
fn stutter(hero: &str, level: usize) -> Made {
    let leaps = (level >= 2).then(|| combo(1, of(level, [0.0, 0.0, 16.0, 12.0]), 100.0, 5.0, &["Ability3@unit"]));
    let chases = Habit { moves: Moves::Chase { of: 1 }, attack: Some(1), combos: leaps.into_iter().collect(), ..Habit::default() };
    let rests = Habit { moves: Moves::Stand, attack: Some(1), ..Habit::default() };
    let mut plan = simple(vec![], task("Убейте Вариана", vec![Goal::Kill { player: 6 }], 60));
    runs_and_rests(&mut plan, 6, chases, rests, of(level, [[3.0, 1.8], [3.0, 1.5], [3.0, 1.4], [3.0, 1.4]]));
    Made { scenario: Scenario { plan, lost: of(level, [45, 35, 28, 22]), medals: [25.0, 40.0], ..on_the_arena(&[(1, hero, [-6.0, 0.0], HERO_LEVEL), (6, "Varian", [6.0, 0.0], of(level, [12, 13, 14, 14]))]) }, model: format!("flee 6 6.5; leash {} {} 18; attack 6; fresh 0", MIDDLE[0], MIDDLE[1]) }
}
fn targets(hero: &str, level: usize) -> Made {
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    let first = plan.then(start, 0, say("Первая цель"));
    let ring = plan.then(first, 0, Act::Repeat { times: of(level, [5, 6, 7, 8]) });
    let chance = plan.then(ring, 0, Act::Chance);
    let kind = "FootmanMinion".to_owned();
    for [x, y] in [[12.0, 8.0], [-12.0, 8.0], [12.0, -8.0], [-12.0, -8.0], [0.0, 10.0], [0.0, -10.0]] {
        let comes = plan.then(chance, 0, Act::Do { does: Does::Units { kind: kind.clone(), player: 12, count: of(level, [1, 2, 2, 2]), at: at(x, y), attack: None, spread: 0.0 } });
        let gone = plan.then(comes, 0, task("Убейте цель", vec![Goal::Destroy { kind: kind.clone(), players: vec![12] }], of(level, [16, 20, 19, 18])));
        plan.link(gone, 0, ring);
    }
    plan.then(ring, 1, Act::Win);
    super::plan_view::lay_out(&mut plan);
    Made { scenario: Scenario { plan, medals: [of(level, [35.0, 65.0, 75.0, 85.0]), of(level, [48.0, 85.0, 95.0, 105.0])], ..on_the_arena(&[(1, hero, [0.0, 0.0], HERO_LEVEL)]) }, model: "units".into() }
}
fn underfire(hero: &str, level: usize) -> Made {
    let target = Habit { moves: Moves::Wander { zone: [MIDDLE[0] + 4.0, MIDDLE[1] - 5.0, 4.0] }, dodge: of(level, [0.0, 15.0, 30.0, 45.0]), react: 400.0, ..Habit::default() };
    let casts = Habit { moves: Moves::Keep { of: 1, near: 8.0, far: 10.0 }, leash: Some(ALL_OF_IT), combos: vec![combo(1, of(level, [6.0, 5.0, 4.2, 3.4]), of(level, [35.0, 60.0, 80.0, 95.0]), 12.0, &["Ability3", "Ability2"])], ..Habit::default() };
    let mut plan = simple(vec![behave(6, target), behave(7, casts)], task("Попадайте по цели", vec![Goal::Land { player: 6, count: of(level, [5, 6, 7, 8]) }], of(level, [80, 80, 85, 95])));
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 4.0);
    Made { scenario: Scenario { plan, hits: of(level, [12, 12, 14, 14]), medals: [30.0, 50.0], ..on_the_arena(&[(1, hero, [-7.0, 0.0], HERO_LEVEL), (6, "Raynor", [4.0, -5.0], 20), (7, "KelThuzad", [4.0, 7.0], HERO_LEVEL)]) }, model: format!("keep 6 5 8; dodge 100 1; cast 6 1.5 100 10 {}; fresh 0", throws(hero).join(" ")) }
}

// ---- the healer
/// How the healers' own buttons are used on a friend.
fn heals(hero: &str) -> &'static str {
    match hero {
        "Rehgar" => "Ability1@unit",
        "LiLi" => "Ability1",
        "Malfurion" => "Ability1@unit",
        _ => "Ability1@unit",
    }
}
fn triage(hero: &str, level: usize) -> Made {
    let hits = |whom: u8| Habit { moves: Moves::Chase { of: whom }, attack: Some(whom), ..Habit::default() };
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    // he turns from one to the other when nobody expects it
    let mut turns = start;
    for (whom, seconds) in [(2, 5.0), (3, 7.0), (2, 4.0), (3, 6.0)] {
        let hit = plan.then(turns, 0, behave(6, hits(whom)));
        turns = plan.then(hit, 0, Act::Wait { when: When::Time { seconds } });
    }
    let first = plan.nodes[1].id;
    plan.link(turns, 0, first);
    let long = plan.then(start, 0, task("Не дайте им умереть", vec![Goal::Survive], of(level, [30, 34, 34, 34])));
    plan.then(long, 0, Act::Win);
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 4.0);
    // the pupil's allies would kill him, and there would be nobody to heal against
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 3.0);
    Made {
        scenario: Scenario { plan, guard: vec![2, 3], ..on_the_arena(&[(1, hero, [-6.0, 0.0], HERO_LEVEL), (2, "Raynor", [0.0, 3.5], HERO_LEVEL), (3, "Jaina", [0.0, -3.5], HERO_LEVEL), (6, "DemonHunter", [5.0, 1.0], of(level, [2, 2, 3, 4]))]) },
        model: format!("heals {}", heals(hero)),
    }
}
fn safeheal(hero: &str, level: usize) -> Made {
    let hits = Habit { moves: Moves::Chase { of: 2 }, attack: Some(2), ..Habit::default() };
    let throws = Habit { moves: Moves::Keep { of: 1, near: 8.0, far: 10.5 }, leash: Some(ALL_OF_IT), combos: vec![combo(1, of(level, [5.0, 4.2, 3.6, 3.0]), of(level, [40.0, 65.0, 85.0, 100.0]), 12.0, &["Ability1"])], ..Habit::default() };
    let mut plan = simple(vec![behave(6, hits), behave(7, throws), behave(2, Habit::default())], task("Лечите и уворачивайтесь", vec![Goal::Survive], of(level, [35, 40, 45, 50])));
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 4.0);
    Made {
        scenario: Scenario { plan, guard: vec![2], hits: of(level, [4, 4, 3, 3]), ..on_the_arena(&[(1, hero, [-8.0, 0.0], HERO_LEVEL), (2, "Raynor", [-2.0, 0.0], HERO_LEVEL), (6, "DemonHunter", [4.0, 0.0], of(level, [4, 6, 8, 10])), (7, "Stitches", [3.0, 7.0], HERO_LEVEL)]) },
        model: format!("strafe 7; leash {} {} 5; dodge 100 1; cast 2 3 100 12 {}; fresh 0", MIDDLE[0] - 7.0, MIDDLE[1], heals(hero)),
    }
}
fn burst(hero: &str, level: usize) -> Made {
    let casts = Habit { moves: Moves::Keep { of: 2, near: 6.0, far: 8.0 }, combos: vec![combo(2, of(level, [7.0, 6.5, 6.0, 5.7]), 100.0, 11.0, &["Ability1", "Ability2"])], ..Habit::default() };
    let mut plan = simple(vec![behave(6, casts), behave(2, Habit::default())], task("Верните ему здоровье", vec![Goal::Survive], of(level, [40, 40, 34, 34])));
    ever_healed(&mut plan, Act::Do { does: Does::Refresh { player: 1 } }, 4.0);
    // the pupil's allies would kill him, and there would be nobody to heal against
    ever_healed(&mut plan, Act::Do { does: Does::Vitals { player: 6, life: 100.0, energy: 100.0 } }, 3.0);
    Made {
        scenario: Scenario { plan, guard: vec![2], ..on_the_arena(&[(1, hero, [-6.0, 0.0], HERO_LEVEL), (2, "Raynor", [0.0, 0.0], HERO_LEVEL), (6, "Jaina", [7.0, 0.0], 8)]) },
        model: format!("stand; cast 2 3 100 12 {}; fresh 0", heals(hero)),
    }
}

fn follow(hero: &str, level: usize) -> Made {
    let walks = Habit { moves: Moves::Route { points: vec![at(-12.0, -6.0), at(-4.0, 6.0), at(6.0, 6.0), at(2.0, -8.0)], turn: Turn::Loop }, ..Habit::default() };
    let casts = Habit { moves: Moves::Keep { of: 2, near: 8.0, far: 10.0 }, leash: Some(ALL_OF_IT), combos: vec![combo(1, of(level, [7.0, 6.0, 5.0, 4.2]), of(level, [35.0, 60.0, 80.0, 95.0]), 12.5, if level < 2 { &["Ability3"] } else { &["Ability3", "Ability2"] })], ..Habit::default() };
    let long = of(level, [25.0, 30.0, 35.0, 40.0]);
    let plan = simple(vec![behave(2, walks), behave(6, casts)], task("Держитесь рядом с союзником", vec![Goal::Stay { player: 2, reach: of(level, [7.0, 6.5, 6.0, 5.5]), seconds: long }], long as u32 + of(level, [15, 14, 14, 14])));
    Made { scenario: Scenario { plan, hits: of(level, [7, 8, 12, 16]), ..on_the_arena(&[(1, hero, [-14.0, -4.0], HERO_LEVEL), (2, "Raynor", [-11.0, -4.0], HERO_LEVEL), (6, "KelThuzad", [3.0, 2.0], HERO_LEVEL)]) }, model: "keep 2 1.5 4; dodge 100 1".into() }
}

// ---- on the game's own maps
/// The lower lane of the river map, whose gate of the blue fort stands at 122, 57 (missions.rs, `solo`).
fn clash(hero: &str, level: usize) -> Made {
    let mut plan = Plan::default();
    let start = plan.add([0.0, 0.0], Act::Start);
    // below «Мастер» a hunter only comes near, and the game's own AI does the rest: too little for a fight
    let difficulty = 14;
    plan.then(start, 0, Act::Do { does: Does::Waves { on: true } });
    plan.then(start, 0, Act::Do { does: Does::Ai { player: 6, on: true, difficulty } });
    let late = plan.then(start, 0, Act::Wait { when: When::Time { seconds: 25.0 } });
    let warned = plan.then(late, 0, say("Пять секунд до боя"));
    let now = plan.then(warned, 0, Act::Wait { when: When::Time { seconds: 5.0 } });
    let enemies: &[u8] = if level < 2 { &[6, 7] } else { &[6, 7, 8] };
    enemies.iter().for_each(|player| drop(plan.then(now, 0, Act::Do { does: Does::Hunt { player: *player, prey: 1, difficulty } })));
    let fight = plan.then(now, 0, task("Переживите бой", vec![Goal::Survive], of(level, [25, 28, 28, 30])));
    plan.then(fight, 0, Act::Win);
    super::plan_view::lay_out(&mut plan);
    let strong = of(level, [4, 6, 4, 4]);
    let place = [stand(1, hero, [126.0, 57.5], 0.0, HERO_LEVEL), stand(6, "Thrall", [156.0, 57.5], 180.0, strong), stand(7, "Illidan", [144.0, 77.0], 270.0, strong), stand(8, "Muradin", [148.0, 43.5], 90.0, strong)].concat();
    Made { scenario: Scenario { ground: "tank-river".into(), you: 1, place, plan, ..Scenario::default() }, model: "ai 14".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_level_of_every_one_is_whole() {
        for one in ALL {
            for level in 0..4 {
                for hero in one.heroes {
                    let made = one.scenario(hero, level);
                    assert_eq!(made.lacks(), None, "{} {level}", one.id);
                    assert_eq!(Scenario::read(&made.write()).as_ref(), Ok(&made), "{} {level}", one.id);
                    assert!(made.heroes().0.contains(&1), "{}", one.id);
                    // nobody begins outside
                    if made.ground != "tank-river" {
                        assert!(made.places().iter().all(|(_, [x, y], _)| (x - MIDDLE[0]).abs() < 30.0 && (y - MIDDLE[1]).abs() < 18.0), "{} {level}", one.id);
                    }
                }
            }
            assert_eq!(of_a_result(&one.result_of(2)).map(|(of, level)| (of.id, level)), Some((one.id, 2)));
        }
        assert!(ROLES.iter().all(|role| ALL.iter().any(|one| one.role == role.0)));
    }
    #[test]
    fn a_route_can_be_walked_back() {
        let habit = Habit { moves: Moves::Route { points: vec![at(0.0, 0.0), at(4.0, 0.0)], turn: Turn::Back }, ..Habit::default() };
        assert_eq!(habit.line(), "route back 80,68 84,68");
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
