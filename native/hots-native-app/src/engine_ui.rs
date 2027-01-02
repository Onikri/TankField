//! The client's window over the picture of the game's engine (engine_view.rs): the mouse and the keys that lead the heroes of the
//! sandbox, and what stands beside the picture. Everything about heroes, abilities and texts is asked of the engine's own data.
//! The panels the engine draws are a picture only: the presses are taken here and become commands of the engine.

use crate::egui::{self, Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, Vec2};
use crate::engine_view::{Engine, Stage};
use crate::engine_keys::{self, Act, Cast};
use crate::NativeApp;
use hots_play::play::{
    aim, groups,
    live::{Command, Target, HIS_MOUNT},
    surface::{
        look::{Answer, Ask, Ready, Seen, State, Talent, Unit},
        Shared,
    },
};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

// c_gameCatalog... and c_classIdC... of the script's constants (galaxy-abi-98785.json)
const ABILITIES: u32 = 0;
const BUTTONS: u32 = 16;
const ACTORS: u32 = 4;
pub const HEROES: u32 = 40;
const UNITS: u32 = 83;
const EFFECT_TARGET: i32 = 9;
const MORPH_PLACEMENT: i32 = 11;
const REDIRECT_TARGET: i32 = 15;

/// The frames of the game's interface that are off from the start: its own bar of the replay, the client has one.
const REPLAY_BAR: &str = "GameUI/UIContainer/FullscreenUpperContainer/ObserverPanelMovingContainer/ReplayPanel";
pub fn panels(engine: &Engine) -> Vec<String> {
    std::iter::once(REPLAY_BAR.to_owned()).chain(engine.map.panels()).chain(crate::map_editor::hidden(engine)).collect()
}
pub use crate::engine_console::{height as console_height, show as console};
pub use crate::engine_hero::{keys, spot};
pub use crate::engine_wardrobe::page as skins;
pub use crate::engine_map::{menu as map_menu, show as map_show, switches as panel_switches};

/// What the next click into the picture does instead of an order.
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    Move(u32),
    Unit { kind: String, player: u8 },
}
/// A button of a hero's command card, as its unit's data has it.
#[derive(Clone, Debug)]
pub struct Button {
    pub slot: String,
    pub face: String,
    pub icon: String,
    pub ability: String,
    pub index: u8,
    /// Its name in the game's language.
    pub name: String,
    /// It asks for a place or a unit.
    pub aims: bool,
    /// Its aim is a place and a direction, drawn with the button held (the ability's `VectorRange` in the data): AlarakTelekinesis.
    pub drawn: bool,
}
/// In the place of a button's number: the unit under the cursor is chosen, or something is put there.
const CHOOSE: usize = usize::MAX;
const PLACE: usize = usize::MAX - 1;
#[derive(Clone, Copy, Debug)]
pub struct Click {
    ask: u64,
    queued: bool,
    /// None: the right button.
    button: Option<usize>,
    /// Where the drawing began: the question for that place, then the place.
    from: Option<(u64, Option<[f32; 2]>)>,
    /// The button is aimed by hand: refused, it goes on being aimed.
    stays: bool,
    /// The left button in the views of a person (engine_walk.rs): for a unit it is the right click, on the ground nothing.
    strikes: bool,
}
/// An ability that is being drawn: from the press of the mouse, or of the ability's key when it is done at once, to the release.
#[derive(Clone, Copy, Debug)]
pub struct Drawing {
    from: u64,
    at: [f32; 2],
    button: usize,
    queued: bool,
    /// The command (engine_keys.rs) whose key is held in the button's place.
    key: Option<&'static str>,
}
/// The right button that is still down after its click: the hero goes on to where the pointer is.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    asked: Option<u64>,
    at: [f32; 3],
    /// The loop it was told at last.
    told: u32,
}
#[derive(Default)]
pub struct Tactics {
    /// The unit that is led, and its type.
    pub unit: Option<(u32, u32)>,
    /// Unit type -> hero, of all heroes of the game.
    heroes: Option<Arc<HashMap<String, Hero>>>,
    heroes_to_come: Option<Receiver<HashMap<String, Hero>>>,
    /// All kinds of units there are in the game's data.
    pub kinds: Arc<Vec<String>>,
    kinds_to_come: Option<Receiver<Vec<String>>>,
    pub card: Vec<Button>,
    card_to_come: Option<Receiver<Vec<Button>>>,
    /// The button that waits for its aim.
    pub aiming: Option<usize>,
    /// The command whose key, let go, casts what waits for its aim.
    on_up: Option<&'static str>,
    right_is_down: bool,
    held: Option<Held>,
    pub placing: Option<Aim>,
    pub walk: crate::engine_walk::Walk,
    /// Level, cooldowns, talents taken, asked for anew all the time; and all the talents there are.
    pub state: State,
    state_asked: Option<(u64, Instant)>,
    pub tree: Vec<Talent>,
    tree_to_come: Option<Receiver<Vec<Talent>>>,
    clicks: Vec<Click>,
    pub drawing: Option<Drawing>,
    /// The player of the led hero; and one whose new hero is led as soon as it stands.
    pub player: u8,
    /// By player: his hero, and as what unit he is one. In the air Deathwing is the same unit of another kind that is no hero's in the data.
    known: [Option<(u32, u32)>; 11],
    lead_next: Option<(u8, Option<u32>, Instant)>,
    /// The group that was selected last by its key, and when.
    group: Option<(u8, Instant)>,
    pub wardrobe: crate::engine_wardrobe::Wardrobe,
    last: String,
}

/// An answer of the engine, for a thread that can wait.
fn wait(shared: &Shared, what: Ask) -> Option<Answer> {
    let (ask, since) = (shared.talk.ask(what), Instant::now());
    while since.elapsed() < Duration::from_secs(30) {
        if let Some(answer) = shared.talk.told(ask) {
            return Some(answer);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}
pub fn text(shared: &Shared, what: Ask) -> Option<String> {
    match wait(shared, what)? {
        Answer::Text(text) => Some(text),
        _ => None,
    }
}
fn number(shared: &Shared, what: Ask) -> Option<i32> {
    match wait(shared, what)? {
        Answer::Number(number) => Some(number),
        _ => None,
    }
}
/// A hero as the game's data has it (the client's own catalog can be older than the game).
#[derive(Clone, Debug, Default)]
pub struct Hero {
    pub id: String,
    pub name: String,
    pub role: &'static str,
    /// Its body belongs to another hero as well (Cho and Gall).
    pub half: bool,
    /// The pictures of the party frame and of the target's frame.
    pub banner: String,
    pub face: String,
    /// The one of the game's score table: the data of some heroes names a face that the game does not have.
    pub table: String,
}
fn role(name: &str) -> &'static str {
    match name {
        "Warrior" => "Боец",
        "Damage" => "Убийца",
        "Support" => "Поддержка",
        "Specialist" => "Специалист",
        "Multiclass" => "Универсал",
        _ => "",
    }
}
/// The answers to many questions at once: one after another each would take a picture's time.
pub fn answers(shared: &Shared, asks: Vec<Ask>) -> Option<Vec<Answer>> {
    let asks: Vec<u64> = asks.into_iter().map(|ask| shared.talk.ask(ask)).collect();
    let since = Instant::now();
    asks.into_iter()
        .map(|ask| loop {
            match shared.talk.told(ask) {
                Some(answer) => return Some(answer),
                None if since.elapsed() > Duration::from_secs(30) => return None,
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        })
        .collect()
}
fn all(shared: &Shared, asks: Vec<Ask>) -> Option<Vec<String>> {
    answers(shared, asks)?.into_iter().map(|answer| if let Answer::Text(text) = answer { Some(text) } else { None }).collect()
}
fn read_heroes(shared: &Shared) -> Option<HashMap<String, Hero>> {
    let Answer::List(ids) = wait(shared, Ask::Entries(HEROES))? else { return None };
    let field = |hero: &String, name: &str| Ask::Field(HEROES, hero.clone(), name.to_owned());
    let told = all(shared, ids.iter().flat_map(|hero| [field(hero, "Unit"), field(hero, "Role"), Ask::Text(format!("Hero/Name/{hero}")), field(hero, "Flags[IsSharedControlHero]")]).collect())?;
    let units: Vec<&String> = told.iter().step_by(4).collect();
    let actor = |unit: &String, name: &str| Ask::Field(ACTORS, unit.clone(), name.to_owned());
    let mut pictures = all(shared, units.iter().flat_map(|unit| [actor(unit, "GroupIcon.Image[0]"), actor(unit, "HeroIcon")]).collect())?;
    // the later heroes have no sign of their own for the small map: many have the same one, a crest. They have the picture of the game's score table
    let same: HashMap<String, usize> = pictures.iter().skip(1).step_by(2).fold(HashMap::new(), |mut all, path| {
        *all.entry(path.clone()).or_default() += 1;
        all
    });
    let crest: Vec<usize> = (0..ids.len()).filter(|k| same.get(&pictures[k * 2 + 1]).is_some_and(|many| *many > 3)).collect();
    let tables = all(shared, ids.iter().map(|hero| field(hero, "LeaderboardImage")).collect())?;
    for k in crest {
        if !tables[k].is_empty() {
            pictures[k * 2 + 1] = tables[k].clone();
        }
    }
    // a part of a hero (Abathur's symbiote) is an entry too, made from the hero's and with its unit: the hero comes first
    let heroes = ids.iter().enumerate().rev().map(|(k, id)| {
        let hero = Hero { id: id.clone(), name: told[k * 4 + 2].clone(), role: role(&told[k * 4 + 1]), half: told[k * 4 + 3] == "1", banner: pictures[k * 2].clone(), face: pictures[k * 2 + 1].clone(), table: tables[k].clone() };
        (units[k].clone(), hero)
    });
    Some(heroes.collect())
}
pub(crate) fn read_card(shared: &Shared, unit: &str) -> Option<Vec<Button>> {
    const LAYOUT: &str = "CardLayouts[0].LayoutButtons";
    let count = number(shared, Ask::Count(UNITS, unit.to_owned(), LAYOUT.to_owned()))?;
    let field = |k: i32, name: &str| Ask::Field(UNITS, unit.to_owned(), format!("{LAYOUT}[{k}].{name}"));
    let told = all(shared, (0..count).flat_map(|k| [field(k, "Slot"), field(k, "Face"), field(k, "AbilCmd")]).collect())?;
    let commands: Vec<String> = told.chunks_exact(3).map(|told| told[2].clone()).filter(|command| !command.split(',').next().unwrap_or_default().is_empty()).collect();
    let mut card: Vec<Button> = told
        .chunks_exact(3)
        .filter_map(|told| {
            crate::write_runtime_log(&format!("[ENGINE] {unit} button: slot={} face={} command={}", told[0], told[1], told[2]));
            let ability = told[2].split(',').next().unwrap_or_default();
            let button = Button { slot: told[0].clone(), face: told[1].clone(), icon: String::new(), ability: ability.to_owned(), index: 0, name: String::new(), aims: false, drawn: false };
            (!ability.is_empty()).then_some(button)
        })
        .collect();
    let icons = all(shared, card.iter().map(|button| Ask::Field(BUTTONS, button.face.clone(), "Icon".to_owned())).collect())?;
    let classes = answers(shared, card.iter().map(|button| Ask::Class(ABILITIES, button.ability.clone())).collect())?;
    let ranges = all(shared, card.iter().map(|button| Ask::Field(ABILITIES, button.ability.clone(), "VectorRange".to_owned())).collect())?;
    let names = all(shared, card.iter().map(|button| Ask::Text(format!("Button/Name/{}", button.face))).collect())?;
    for ((((button, icon), class), range), (name, command)) in card.iter_mut().zip(icons).zip(classes).zip(ranges).zip(names.into_iter().zip(commands)) {
        button.name = name;
        match command.split_once(',').map(|(_, index)| (index.trim(), index.trim().parse())) {
            Some((_, Ok(index))) => button.index = index,
            Some((word, _)) if !word.is_empty() && word != "Execute" => button.ability = command, // `stop,Dance`: the engine knows the number
            _ => {}
        }
        button.icon = icon;
        button.drawn = range.split(',').any(|end| end.trim().parse::<f32>().is_ok_and(|end| end != 0.0));
        button.aims = matches!(class, Answer::Number(EFFECT_TARGET | MORPH_PLACEMENT | REDIRECT_TARGET));
    }
    Some(card)
}
pub fn in_the_background<T: Send + 'static>(engine: &Engine, work: impl FnOnce(&Shared) -> Option<T> + Send + 'static) -> Receiver<T> {
    let (to, from) = channel();
    let shared = engine.shared.clone();
    std::thread::spawn(move || {
        if let Some(found) = work(&shared) {
            let _ = to.send(found);
        }
    });
    from
}

impl Tactics {
    pub fn report(&self, seen: &Seen) -> serde_json::Value {
        let led = self.unit.and_then(|(tag, _)| seen.units.iter().find(|unit| unit.tag == tag));
        let heroes = seen.units.iter().filter(|unit| (1..=10).contains(&unit.player) && self.hero_of(seen.kinds.get(&unit.kind)).is_some());
        let heroes: Vec<_> = heroes.map(|unit| serde_json::json!({"player": unit.player, "at": unit.at, "life": unit.life, "energy": unit.energy})).collect();
        serde_json::json!({
            "loop": seen.at, "heroes": heroes, "units": seen.units.len(), "kinds": self.kinds.len(), "placing": format!("{:?}", self.placing), "heroes_known": self.heroes.as_ref().map(|heroes| heroes.len()),
            "led": led.map(|unit| serde_json::json!({"tag": unit.tag, "type": seen.kinds.get(&unit.kind), "player": unit.player, "at": unit.at,
                "height": unit.height, "life": unit.life, "energy": unit.energy})),
            "card": self.card.iter().map(|b| format!("{} {} {},{} aims={} drawn={}", b.slot, b.face, b.ability, b.index, b.aims, b.drawn)).collect::<Vec<_>>(),
            "state": format!("{:?}", self.state), "tree": self.tree.len(), "aiming": self.aiming, "walk": format!("{:?}", self.walk), "wardrobe": self.wardrobe.report(), "led_units": self.state.led, "held": format!("{:?}", self.held), "last": self.last,
        })
    }
    /// What was sent last, for the automation.
    pub fn order(&mut self, order: &Command, why: &str) {
        self.last = format!("{order:?} {why}");
    }
    /// By their units, once they are read.
    pub fn heroes(&self) -> Option<&HashMap<String, Hero>> {
        self.heroes.as_deref()
    }
    pub fn knows_the_heroes(&self) -> bool {
        self.heroes.is_some()
    }
    /// The unit of the hero with this name in the data.
    pub fn unit_of(&self, hero: &str) -> Option<String> {
        self.heroes.as_ref()?.iter().find(|(_, one)| one.id == hero).map(|(unit, _)| unit.clone())
    }
    pub fn hero_of(&self, kind: Option<&String>) -> Option<&String> {
        self.heroes.as_ref()?.get(kind?).map(|hero| &hero.id)
    }
}

fn hero_among(engine: &Engine, seen: &Seen, player: u8) -> Option<Unit> {
    let hero = seen.units.iter().find(|unit| unit.player == player && engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some()).copied().or_else(|| {
        let (tag, kind) = (*engine.tactics.known.get(usize::from(player))?)?;
        seen.units.iter().find(|unit| unit.tag == tag && unit.player == player).map(|unit| Unit { kind, ..*unit })
    })?;
    // in another unit he is still this hero
    let other = (!hero.in_play).then(|| seen.heroes.get(usize::from(player))).flatten();
    Some(other.and_then(|tag| seen.units.iter().find(|unit| unit.tag == *tag && unit.in_play)).map_or(hero, |unit| Unit { kind: hero.kind, ..*unit }))
}
pub fn hero_of_player(engine: &Engine, player: u8) -> Option<u32> {
    hero_among(engine, &engine.seen(), player).map(|unit| unit.tag)
}
pub const IS_BUILT_IN: bool = true;
/// A replay from the client's list.
pub fn open(app: &mut NativeApp, replay: &std::path::Path) {
    // A replay file always starts with its recorded commands. The workspace
    // the file picker was opened from must not grant control of the match.
    app.workspace = crate::Workspace::Replay;
    app.replay_list_open = false;
    if let Some(engine) = &mut app.engine {
        if let Some(build) = crate::replay_passport::other_build(replay) {
            if !crate::replay_passport::plays(build) {
                let known = crate::replay_passport::builds().iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
                engine.error = Some(format!("Этот реплей записан в версии игры {build}, а клиент знает версии {known}"));
            } else if let Err(error) = begin_anew(build, replay.as_os_str(), false) {
                engine.error = Some(format!("Клиент не запустился с версией {build}: {error}"));
            } else {
                app.leaves = true;
            }
            return;
        }
        engine.open(replay, false);
    }
}
const TO_OPEN: &str = "TANK_FIELD_OPEN";
const AS_SANDBOX: &str = "TANK_FIELD_OPEN_SANDBOX";
const START: &str = "start";
const NOTHING: &str = "nothing";
/// The user has chosen another version of the game: the client goes on with its engine, no match is open there yet.
pub fn change_build(app: &mut NativeApp, build: u32) {
    match begin_anew(build, NOTHING.as_ref(), app.workspace == crate::Workspace::Tactics) {
        Ok(()) => app.leaves = true,
        Err(error) => crate::write_runtime_log(&format!("[ENGINE] no other run with {build}: {error}")),
    }
}
/// Builds with known local content identifiers.
pub fn has_sandbox(build: u32) -> bool {
    matches!(build, 98785 | 98858)
}
/// Another version of the game needs the engine's place in memory for itself: the client begins anew with it and goes on with `what`.
fn begin_anew(build: u32, what: &std::ffi::OsStr, sandbox: bool) -> std::io::Result<()> {
    crate::write_runtime_log(&format!("[ENGINE] the client begins anew with the engine of {build}"));
    let mut next = std::process::Command::new(std::env::current_exe()?);
    next.args(std::env::args_os().skip(1)).env(crate::replay_passport::OF_BUILD, build.to_string()).env(TO_OPEN, what);
    if sandbox { next.env(AS_SANDBOX, "1") } else { next.env_remove(AS_SANDBOX) };
    next.spawn().map(|_| ())
}
/// The run before this one is still closing, and until it has gone its memory is not free: the engine is tried again for a while.
pub fn waits_for_the_one_before() -> bool {
    static SINCE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    std::env::var_os(TO_OPEN).is_some() && SINCE.get_or_init(std::time::Instant::now).elapsed().as_secs() < 20
}
/// What the run before this one was asked for: shown at once, opened as soon as the engine is there.
pub fn handed_over(app: &mut NativeApp) {
    static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(what) = std::env::var_os(TO_OPEN).filter(|_| !TAKEN.load(std::sync::atomic::Ordering::Relaxed)) else { return };
    // once: the engine takes a while to come, and the user may have gone to another page by then
    if !SHOWN.swap(true, std::sync::atomic::Ordering::Relaxed) {
        app.workspace = if std::env::var_os(AS_SANDBOX).is_some() { crate::Workspace::Tactics } else { crate::Workspace::Replay };
    }
    if app.engine.is_some() {
        TAKEN.store(true, std::sync::atomic::Ordering::Relaxed);
        if what == START {
            open_start(app)
        } else if what != NOTHING {
            open(app, std::path::Path::new(&what))
        }
    }
}
/// The sandbox without a replay.
pub fn open_start(app: &mut NativeApp) {
    crate::engine_training::open(app);
}
/// A double click on a hero in the client's lists.
pub fn focus(app: &mut NativeApp, player: u32) {
    if let Some(engine) = &mut app.engine {
        engine.focus = hero_of_player(engine, player as u8);
    }
}
/// The client's number of the hero a player has in the engine's match; 0: none.
pub fn hero_index(engine: &Engine, player: u8) -> usize {
    let seen = engine.seen();
    let Some(kind) = hero_among(engine, &seen, player).and_then(|unit| seen.kinds.get(&unit.kind)) else { return 0 };
    match crate::hero_catalog::index_by_unit_type(kind) {
        0 => engine.tactics.hero_of(Some(kind)).map_or(0, |id| crate::hero_catalog::index_by_id(id)),
        index => index,
    }
}
/// The hero with this number in the client's list, as the game's data has him: by his unit, or by his name when the list has another unit for him
/// (one of the Lost Vikings, where the data has the one that leads all three).
pub fn in_the_data(engine: &Engine, index: usize) -> Option<&Hero> {
    let (hero, heroes) = (crate::hero_catalog::hero(index)?, engine.tactics.heroes.as_ref()?);
    heroes.get(&hero.unit_type).or_else(|| heroes.values().find(|known| known.id == hero.id))
}
pub fn roster(app: &NativeApp, player: u32) -> usize {
    app.engine.as_ref().map_or(0, |engine| hero_index(engine, player as u8))
}
/// The hero a player has in the engine's match.
pub fn hero(app: &NativeApp, player: u32) -> Option<Hero> {
    let engine = app.engine.as_ref()?;
    let seen = engine.seen();
    let unit = hero_among(engine, &seen, player as u8)?;
    engine.tactics.heroes.as_ref()?.get(seen.kinds.get(&unit.kind)?).cloned()
}
/// The nick of who led him in the replay that is watched, or the name of who plays him in the room.
pub fn nick(app: &NativeApp, player: u32) -> Option<String> {
    let engine = app.engine.as_ref()?;
    engine.nick(player as u8).or_else(|| crate::engine_room::plays(engine, player as u8))
}
/// Its picture: the wide one of the party frame, or the face.
pub fn picture(context: &eframe::egui::Context, app: &mut NativeApp, player: u32, wide: bool) -> Option<eframe::egui::TextureId> {
    let hero = hero(app, player)?;
    let path = if wide { hero.banner } else if app.runtime_ui_assets.failure(&hero.face).is_some() { hero.table } else { hero.face };
    (!path.is_empty()).then(|| app.runtime_ui_assets.texture(context, &path)).flatten()
}
/// Another hero can be taken in the client's lists.
pub fn may_pick(app: &NativeApp) -> bool {
    app.engine.as_ref().is_some_and(|engine| engine.sandbox && engine.stage == Stage::Running)
}
/// Life now and at most.
pub fn life(app: &NativeApp, player: u32) -> Option<[f32; 2]> {
    let engine = app.engine.as_ref()?;
    hero_among(engine, &engine.seen(), player as u8).map(|unit| [unit.life, unit.life_max])
}
/// The client's lists: this player's hero is chosen.
pub fn choose(app: &mut NativeApp, player: u32) {
    if let Some(engine) = &mut app.engine {
        let _ = lead_from_here(engine, player as u8);
    }
}
/// Another hero for a player: where the old one stands, or in the middle of the picture.
pub fn pick_hero(app: &mut NativeApp, player: u32, index: usize) {
    if let Some(engine) = app.engine.as_mut().filter(|engine| engine.sandbox) {
        pick(engine, player, index, None);
    }
}
/// `skin`: its link in the data, empty for the plain one; none: as the engine dresses a new hero by itself.
pub fn pick(engine: &mut Engine, player: u32, index: usize, skin: Option<&str>) {
    let seen = engine.seen();
    let player = player as u8;
    let old = hero_among(engine, &seen, player);
    let Some(hero) = crate::hero_catalog::hero(index) else {
        if let Some(unit) = old {
            engine.send(Command::Remove(unit.tag));
        }
        return;
    };
    let heroes = engine.tactics.heroes.as_ref();
    let Some((name, half)) = in_the_data(engine, index).map(|hero| (hero.id.clone(), hero.half)) else {
        engine.refused = Some((format!("в данных игры нет героя {}", hero.name), Instant::now()));
        return;
    };
    // One body for two players of a team, Cho and Gall: a hero of that kind comes with the other one, for an ally.
    let other = heroes.filter(|_| half).and_then(|heroes| heroes.values().find(|hero| hero.half && hero.id != name)).map(|hero| hero.id.clone());
    let level = if engine.tactics.unit.is_some_and(|(tag, _)| old.is_some_and(|old| old.tag == tag)) { engine.tactics.state.level.clamp(1, 30) as u8 } else { 1 };
    let shown = engine.shared.talk.cameras().shown.at;
    // A map that makes no first hero leaves the camera beside the field: there the middle of the field is meant.
    let field = engine.shared.talk.layout().map.map(|map| map.world);
    let is_there = field.is_none_or(|[left, low, right, high]| (left..=right).contains(&shown[0]) && (low..=high).contains(&shown[1]));
    let middle = field.filter(|_| !is_there).map(|[left, low, right, high]| [(left + right) / 2.0, (low + high) / 2.0]);
    let at = old.map(|unit| unit.at).or(middle).unwrap_or([shown[0], shown[1]]);
    let ally = other.and_then(|other| {
        let first = if player <= 5 { 1 } else { 6 };
        let allies: Vec<u8> = (1..5).map(|k| first + (player - first + k) % 5).collect();
        let of = |ally: u8| hero_among(engine, &seen, ally).map(|unit| engine.tactics.hero_of(seen.kinds.get(&unit.kind)).cloned());
        let is_there = allies.iter().any(|ally| of(*ally).flatten().as_ref() == Some(&other));
        // who has no hero yet, or the next one
        (!is_there).then(|| (allies.iter().copied().find(|ally| of(*ally).is_none()).unwrap_or(allies[0]), other))
    });
    engine.tactics.lead_next = Some((player, old.map(|unit| unit.tag), Instant::now()));
    for (player, hero) in std::iter::once((player, name)).chain(ally) {
        keep_the_ai_away(engine, player);
        if let Some(skin) = skin { // two of one body have one skin
            engine.send(Command::Look { player, skin: skin.to_owned(), mount: HIS_MOUNT.to_owned() });
        }
        engine.send(Command::Hero { player, hero, at, level, talents: Vec::new() });
    }
}
/// The match began with one player and the rest of them computers, whose heroes the game's own AI takes; who plays is what the box says. The
/// change of a hero goes on with the AI as it was, so it is told before.
pub fn keep_the_ai_away(engine: &mut Engine, player: u8) {
    let sand = &engine.box_of_sand;
    if !sand.led_by_ai.get(usize::from(player)).copied().unwrap_or_default() {
        let difficulty = sand.difficulty;
        engine.send(Command::Ai { player, on: false, difficulty });
    }
}
/// The buttons to be seen, in the order of the game's panel: of those that share a slot the one that can be used now.
pub fn shown_buttons(card: &[Button], state: &State) -> Vec<usize> {
    const SLOTS: [&str; 11] = ["Ability1", "Ability2", "Ability3", "Heroic", "Trait", "Active1", "Active2", "Active3", "Active4", "Active5", "Active6"];
    let is = |k: usize, what: fn(&Ready) -> bool| state.buttons.get(k).is_some_and(what);
    SLOTS.iter().filter_map(|slot| {
        let here = || (0..card.len()).filter(|k| card[*k].slot == *slot && is(*k, |ready| ready.shown));
        here().find(|k| is(*k, |ready| ready.enabled)).or_else(|| here().next())
    }).collect()
}
/// The hero of this player is led from now on, and the camera goes there.
pub fn lead(engine: &mut Engine, player: u8) -> Result<(), String> {
    lead_from_here(engine, player)?;
    engine.focus = engine.tactics.unit.map(|(tag, _)| tag);
    Ok(())
}
fn lead_from_here(engine: &mut Engine, player: u8) -> Result<(), String> {
    crate::engine_room::may_lead(engine, player)?;
    let seen = engine.seen();
    let found = hero_among(engine, &seen, player);
    let unit = found.map(|unit| (unit.tag, unit.kind)).ok_or(format!("у игрока {player} нет героя"))?;
    engine.tactics.unit = Some(unit);
    engine.tactics.card.clear();
    engine.tactics.tree.clear();
    (engine.tactics.state, engine.tactics.state_asked) = Default::default();
    let_go(engine);
    if let Some(hero) = engine.tactics.hero_of(seen.kinds.get(&unit.1)).cloned() {
        engine.tactics.tree_to_come = Some(in_the_background(engine, move |shared| match wait(shared, Ask::Tree(hero))? {
            Answer::Tree(tree) => Some(tree),
            _ => None,
        }));
    }
    take(engine, unit.0, unit.1);
    Ok(())
}
/// Nothing waits for an aim any more.
pub fn let_go(engine: &mut Engine) {
    (engine.tactics.aiming, engine.tactics.placing, engine.tactics.drawing, engine.tactics.on_up) = (None, None, None, None);
}
/// The buttons of this unit are shown from now on.
fn take(engine: &mut Engine, tag: u32, kind: u32) {
    let name = engine.seen().kinds.get(&kind).cloned().unwrap_or_default();
    engine.tactics.unit = Some((tag, kind));
    engine.tactics.card.clear();
    engine.tactics.state.buttons.clear();
    engine.tactics.card_to_come = Some(in_the_background(engine, move |shared| read_card(shared, &name)));
}
/// The abilities of the led hero that ask for an aim, for the settings: name and button.
pub fn abilities(app: &NativeApp) -> Vec<(String, String)> {
    let Some(engine) = &app.engine else { return Vec::new() };
    let mut all: Vec<(String, String)> = Vec::new();
    for button in engine.tactics.card.iter().filter(|button| button.aims && !button.name.is_empty()) {
        let ability = button.ability.split(',').next().unwrap_or_default(); // the game's word in [QuickCastModes]
        if !all.iter().any(|other| other.1 == ability) {
            all.push((button.name.clone(), ability.to_owned()));
        }
    }
    all
}
/// The keys belong to the hero, not to the client.
pub fn has_the_keys(app: &NativeApp) -> bool {
    app.engine.as_ref().is_some_and(|engine| engine.sandbox && engine.stage == Stage::Running && (app.engine_draws() || app.alone.on()))
}
/// Who gets the orders of the right button, and who those of the card's: what the game has the player select (Abathur and his symbiote).
pub fn who(engine: &Engine, ability: bool) -> Vec<u32> {
    let state = &engine.tactics.state;
    let all = if ability { &state.front } else { &state.led };
    match engine.tactics.unit {
        Some((tag, _)) if !all.contains(&tag) => vec![tag],
        _ => all.clone(),
    }
}

/// The key of a group, or its portrait in the panel. False: he has none of this number now.
pub fn call_a_group(engine: &mut Engine, number: u8) -> bool {
    const AGAIN: Duration = Duration::from_millis(500); // 0x26532e0
    let found = engine.tactics.state.groups.iter().find(|group| group.number == number).map(|group| (group.units[0], group.at));
    let Some((first, at)) = found.filter(|_| engine.sandbox) else { return false };
    let again = engine.tactics.group.replace((number, Instant::now())).is_some_and(|(last, since)| last == number && since.elapsed() < AGAIN);
    select(engine, first, number);
    if again && !engine.rig.lock {
        engine.look_at = at;
    }
    true
}
/// The game has the player lead others now: a group by its number, or this unit.
fn select(engine: &mut Engine, unit: u32, number: u8) {
    let_go(engine);
    let order = Command::Order { units: vec![unit], ability: groups::CHOOSE.to_owned(), index: number, target: Target::None, queued: false };
    engine.tactics.last = format!("{order:?}");
    engine.send(order);
}
/// A click into the picture, in its pixels.
pub fn click(engine: &mut Engine, at: [f32; 2], button: PointerButton, queued: bool) {
    let aiming = engine.tactics.aiming;
    if engine.tactics.placing.is_some() {
        if button == PointerButton::Primary {
            let ask = engine.ask(Ask::Under(at));
            engine.tactics.clicks.push(Click { ask, queued, button: Some(PLACE), from: None, stays: false, strikes: false });
        } else {
            engine.tactics.placing = None;
        }
        return;
    }
    if button == PointerButton::Secondary && engine.tactics.drawing.take().is_some() {
        return; // it lets the drawing go too
    }
    if let (PointerButton::Primary, Some(k)) = (button, aiming.filter(|k| engine.tactics.card.get(*k).is_some_and(|button| button.drawn))) {
        begin_drawing(engine, k, at, queued, None);
        return;
    }
    let button = match (button, aiming) {
        (PointerButton::Primary, None) => Some(CHOOSE),
        (PointerButton::Primary, Some(k)) => Some(k),
        (PointerButton::Secondary, Some(_)) => {
            engine.tactics.aiming = None; // the right button lets the aim go
            return;
        }
        (PointerButton::Secondary, None) => None,
        _ => return,
    };
    if button.is_some() && engine.tactics.clicks.iter().any(|click| click.stays && click.button == button) {
        return; // the one before has no answer yet
    }
    let ask = if button == Some(CHOOSE) {
        engine.ask(Ask::Under(at))
    } else {
        if engine.tactics.unit.is_none() {
            return;
        }
        let (ability, index) = button.and_then(|k| engine.tactics.card.get(k)).map_or((String::new(), 0), |button| (button.ability.clone(), button.index));
        engine.ask(Ask::Click { at, player: engine.tactics.player, ability, index })
    };
    // what the game refuses goes on being aimed (0x73de40): the aim is over when it is known that the order goes
    let stays = button.is_some() && button != Some(CHOOSE);
    engine.tactics.clicks.push(Click { ask, queued, button, from: None, stays, strikes: false });
    engine.tactics.on_up = None;
    if !stays {
        engine.tactics.aiming = None;
    }
}
/// The left button at what stands in the middle of the picture.
fn strike(engine: &mut Engine, at: [f32; 2]) {
    let ask = engine.ask(Ask::Click { at, player: engine.tactics.player, ability: String::new(), index: 0 });
    engine.tactics.clicks.push(Click { ask, queued: false, button: None, from: None, stays: false, strikes: true });
}
fn begin_drawing(engine: &mut Engine, button: usize, at: [f32; 2], queued: bool, key: Option<&'static str>) {
    let from = engine.ask(Ask::Under(at));
    engine.tactics.drawing = Some(Drawing { from, at, button, queued, key });
    engine.tactics.aiming = None;
}
/// The button is let go here, in the picture's pixels: the ability is done along the way from the press. How far it goes the engine knows
/// (0xa925e0), and the way the hero looks is taken when nothing was drawn.
fn end_drawing(engine: &mut Engine, at: [f32; 2]) {
    let Some(Drawing { from, button, queued, .. }) = engine.tactics.drawing.take() else { return };
    let ask = engine.ask(Ask::Under(at));
    engine.tactics.clicks.push(Click { ask, queued, button: Some(button), from: Some((from, None)), stays: false, strikes: false });
}

/// A button of the card: done at once, or the next click is its aim.
pub fn press(engine: &mut Engine, slot: &str, queued: bool) {
    if let Some(k) = button_of(engine, slot) {
        press_button(engine, k, queued);
    }
}
pub fn button_of(engine: &Engine, slot: &str) -> Option<usize> {
    let Tactics { card, state, .. } = &engine.tactics;
    let here = || (0..card.len()).filter(|k| card[*k].slot == slot && state.buttons.get(*k).is_some_and(|ready| ready.shown));
    here().find(|k| state.buttons[*k].enabled).or_else(|| here().next())
}
/// Alt and the key: the hero itself is the aim (UI/Hotkey/CommandButtonSelf00 and on).
fn press_on_itself(engine: &mut Engine, slot: &str, queued: bool) {
    let (Some((tag, _)), Some(k)) = (engine.tactics.unit, button_of(engine, slot)) else { return };
    let button = &engine.tactics.card[k];
    let target = if button.aims { Target::Unit(tag) } else { Target::None };
    let order = Command::Order { units: who(engine, true), ability: button.ability.clone(), index: button.index, target, queued };
    engine.tactics.aiming = None;
    engine.send(order);
}
pub fn press_button(engine: &mut Engine, k: usize, queued: bool) {
    if engine.tactics.unit.is_none() || k >= engine.tactics.card.len() {
        return;
    }
    if !queued && matches!(engine.tactics.card[k].slot.as_str(), "Stop" | "Hold") {
        // A delayed hit test or a held right button must not restart movement.
        let_go(engine);
        engine.tactics.clicks.clear();
        if engine.tactics.held.take().is_some() {
            engine.send(Command::Held { player: engine.tactics.player, at: None });
        }
    }
    engine.tactics.on_up = None;
    if engine.tactics.card[k].aims {
        engine.tactics.aiming = Some(k);
        return;
    }
    let button = &engine.tactics.card[k];
    let order = Command::Order { units: who(engine, true), ability: button.ability.clone(), index: button.index, target: Target::None, queued };
    engine.tactics.aiming = None;
    engine.tactics.last = format!("{order:?}");
    engine.send(order);
}

/// The button that waits for its aim gets this place of the world.
pub fn aim_at(engine: &mut Engine, to: [f32; 2], queued: bool) -> bool {
    if engine.tactics.unit.is_none() || !engine.sandbox {
        return false;
    }
    let units = who(engine, true);
    let Some(button) = engine.tactics.aiming.take().and_then(|k| engine.tactics.card.get(k)) else { return false };
    let order = Command::Order { units, ability: button.ability.clone(), index: button.index, target: Target::Point(to), queued };
    engine.tactics.order(&order, "map");
    engine.send(order);
    true
}

/// What the engine has answered meanwhile goes on to orders.
pub fn go_on(engine: &mut Engine) {
    if engine.stage != Stage::Running {
        return;
    }
    if engine.tactics.heroes.is_none() {
        match engine.tactics.heroes_to_come.as_ref().map(|heroes| heroes.try_recv()) {
            None | Some(Err(TryRecvError::Disconnected)) => engine.tactics.heroes_to_come = Some(in_the_background(engine, read_heroes)),
            Some(Ok(heroes)) => {
                engine.tactics.heroes = Some(Arc::new(heroes));
                engine.tactics.kinds_to_come = Some(in_the_background(engine, |shared| match wait(shared, Ask::Entries(UNITS))? {
                    Answer::List(kinds) => Some(kinds),
                    _ => None,
                }));
            }
            Some(Err(TryRecvError::Empty)) => {}
        }
    }
    if let Some(Ok(card)) = engine.tactics.card_to_come.as_ref().map(|card| card.try_recv()) {
        (engine.tactics.card, engine.tactics.card_to_come) = (card, None);
        engine.tactics.state.buttons.clear();
        engine.tactics.state_asked = None; // what was asked was about the buttons before
    }
    if let Some(Ok(mut kinds)) = engine.tactics.kinds_to_come.as_ref().map(|kinds| kinds.try_recv()) {
        kinds.sort_unstable();
        (engine.tactics.kinds, engine.tactics.kinds_to_come) = (Arc::new(kinds), None);
    }
    if let Some(Ok(tree)) = engine.tactics.tree_to_come.as_ref().map(|tree| tree.try_recv()) {
        (engine.tactics.tree, engine.tactics.tree_to_come) = (tree, None);
    }
    know_the_heroes(engine);
    crate::engine_wardrobe::go_on(engine);
    keep_the_state(engine);
    crate::engine_hero::go_on(engine);
    crate::engine_lessons::go_on(engine);
    crate::animations::go_on(engine);
    crate::engine_arena::poll(engine);
    crate::engine_lab::poll(engine);
    for mut click in std::mem::take(&mut engine.tactics.clicks) {
        if let Some((ask, None)) = click.from {
            match engine.told(ask) {
                Some(Answer::Under { ground: Some([x, y, _]), .. }) => click.from = Some((ask, Some([x, y]))),
                Some(_) => continue, // it began beside the map
                None => {
                    engine.tactics.clicks.push(click);
                    continue;
                }
            }
        }
        let (ground, units) = match engine.told(click.ask) {
            Some(Answer::Under { ground, units }) => (ground, units),
            Some(Answer::Click(Ok(target))) => {
                if click.stays && engine.tactics.aiming == click.button {
                    engine.tactics.aiming = None;
                }
                clicked(engine, &click, target);
                continue;
            }
            // the game would not give this order, and its interface has said why, where it has words for it
            Some(Answer::Click(Err(why))) => {
                crate::write_runtime_log(&format!("[ENGINE] the game takes no such order: {why}"));
                continue;
            }
            Some(_) => continue,
            None => {
                engine.tactics.clicks.push(click);
                continue;
            }
        };
        match click.button {
            Some(CHOOSE) => {
                let seen = engine.seen();
                // one of those he leads by turns: every Viking is in a group
                let own = units.first().filter(|unit| engine.tactics.state.groups.iter().any(|group| group.units.contains(unit)));
                if let Some(unit) = own.copied() {
                    select(engine, unit, groups::THESE);
                    continue;
                }
                let hero = (1..=10).find(|player| hero_among(engine, &seen, *player).is_some_and(|unit| units.contains(&unit.tag)));
                if let Some(player) = hero {
                    let _ = lead_from_here(engine, player);
                }
                continue;
            }
            Some(PLACE) => {
                let Some([x, y, _]) = ground else { continue };
                match engine.tactics.placing.clone() {
                    // several of a kind one after another; the right button ends it
                    Some(Aim::Unit { kind, player }) => engine.send(Command::Unit { kind, player, at: [x, y] }),
                    Some(Aim::Move(unit)) => {
                        engine.send(Command::Move { unit, at: [x, y], facing: 270.0 });
                        engine.tactics.placing = None;
                    }
                    None => {}
                }
                continue;
            }
            _ => {}
        }
        // the end of a drawn one
        let Some(button) = click.button.and_then(|k| engine.tactics.card.get(k)) else { continue };
        if let Some((_, Some(from))) = click.from {
            let target = Target::Vector(from, ground.map_or(from, |at| [at[0], at[1]]));
            let order = Command::Order { units: who(engine, true), ability: button.ability.clone(), index: button.index, target, queued: click.queued };
            engine.tactics.last = format!("{order:?}");
            engine.send(order);
        }
    }
    hold(engine);
}
/// The game's own choice of what a click goes to (play/aim.rs) becomes the order.
fn clicked(engine: &mut Engine, click: &Click, target: Target) {
    let button = match click.button {
        None => None,
        Some(k) => match engine.tactics.card.get(k) {
            Some(button) => Some(button),
            None => return, // the card is another one by now
        },
    };
    let (ability, index) = button.map_or((String::new(), 0), |button| (button.ability.clone(), button.index));
    if click.strikes {
        if !matches!(target, Target::Unit(tag) if engine.tactics.unit.is_none_or(|(own, _)| own != tag)) {
            return;
        }
        engine.send(Command::Held { player: engine.tactics.player, at: None }); // he does not walk on meanwhile
        engine.tactics.walk.strikes = true;
    }
    let order = Command::Order { units: who(engine, click.button.is_some()), ability, index, target, queued: click.queued };
    engine.tactics.last = format!("{order:?}");
    engine.send(order);
    engine.tactics.held = None;
    if let (None, false, Target::Place(at), true) = (click.button, click.queued, target, engine.tactics.right_is_down) {
        engine.send(Command::Held { player: engine.tactics.player, at: Some(at) });
        engine.tactics.held = Some(Held { asked: None, at, told: engine.seen().at });
    }
}
/// The place under the pointer that is held is on its way back.
fn hold(engine: &mut Engine) {
    const AGAIN: u32 = 4; // the engine lets the button go by itself when it hears nothing (tactics.rs, HELD)
    let Some(mut held) = engine.tactics.held else { return };
    let player = engine.tactics.player;
    if !engine.tactics.right_is_down {
        engine.tactics.held = None;
        engine.send(Command::Held { player, at: None });
        return;
    }
    if let Some(Answer::Under { ground, .. }) = held.asked.and_then(|ask| engine.told(ask)) {
        held.asked = None;
        let (at, now) = (ground.unwrap_or(held.at), engine.seen().at);
        if (at != held.at && now != held.told) || now.wrapping_sub(held.told) >= AGAIN {
            (held.at, held.told) = (at, now);
            engine.send(Command::Held { player, at: Some(at) });
        }
    }
    engine.tactics.held = Some(held);
}

fn know_the_heroes(engine: &mut Engine) {
    let seen = engine.seen();
    for unit in seen.units.iter() {
        if engine.tactics.hero_of(seen.kinds.get(&unit.kind)).is_some() {
            if let Some(known) = engine.tactics.known.get_mut(usize::from(unit.player)) {
                *known = Some((unit.tag, unit.kind));
            }
        }
    }
}
/// How the led hero stands, asked for ten times a second; and another unit of the same player when the old one has gone (a hero that is
/// swapped or gets a lower level is made anew).
fn keep_the_state(engine: &mut Engine) {
    if let Some((player, old, since)) = engine.tactics.lead_next {
        if hero_of_player(engine, player).is_some_and(|tag| Some(tag) != old) {
            let _ = lead_from_here(engine, player);
            engine.tactics.lead_next = None;
        } else if since.elapsed() > Duration::from_secs(5) {
            engine.tactics.lead_next = None;
        }
    }
    let Some((tag, kind)) = engine.tactics.unit else { return };
    let seen = engine.seen();
    let Some((player, is)) = seen.units.iter().find(|unit| unit.tag == tag).map(|unit| (unit.player, unit.kind)) else {
        if engine.tactics.player != 0 && hero_among(engine, &seen, engine.tactics.player).is_some() {
            let _ = lead_from_here(engine, engine.tactics.player);
        }
        return;
    };
    engine.tactics.player = player;
    if is != kind {
        take(engine, tag, is); // it has become something else: Deathwing in the air
    }
    if let Some((ask, since)) = engine.tactics.state_asked {
        if let Some(Answer::State(state)) = engine.told(ask) {
            // the game has the player lead another unit now: what his hero's ability gave him, or the hero again
            let front = state.front.first().copied().filter(|front| *front != tag && !state.front.contains(&tag));
            engine.tactics.state = state;
            engine.tactics.state_asked = Some((0, since));
            if let Some(unit) = front.and_then(|front| seen.units.iter().find(|unit| unit.tag == front)) {
                let_go(engine);
                take(engine, unit.tag, unit.kind);
            }
        }
        if engine.tactics.state_asked.is_some_and(|(ask, _)| ask != 0) || since.elapsed() < Duration::from_millis(100) {
            return;
        }
    }
    let buttons = engine.tactics.card.iter().map(|button| (button.ability.clone(), button.index)).collect();
    let talents = engine.tactics.tree.iter().map(|talent| talent.name.clone()).collect();
    let ask = engine.ask(Ask::State { unit: tag, player, buttons, talents });
    engine.tactics.state_asked = Some((ask, Instant::now()));
}

/// A command of the card by its key.
fn cast(engine: &mut Engine, name: &'static str, slot: &str, how: Option<Cast>, at: Option<[f32; 2]>, queued: bool) {
    let Some(k) = button_of(engine, slot) else { return };
    let how = how.unwrap_or_else(|| engine_keys::cast(&engine.tactics.card[k].ability));
    press_button(engine, k, queued);
    if engine.tactics.aiming.is_none() {
        return;
    }
    match how {
        Cast::Off => {}
        Cast::On => cast_here(engine, Some(name), at, queued),
        Cast::OnUp => engine.tactics.on_up = Some(name),
    }
}
/// What waits for its aim gets the place under the pointer: on the map or in the picture.
fn cast_here(engine: &mut Engine, name: Option<&'static str>, at: Option<[f32; 2]>, queued: bool) {
    if let Some(to) = engine.map.under {
        aim_at(engine, to, queued);
    } else if let Some(at) = at {
        click(engine, at, PointerButton::Primary, queued);
        engine.tactics.aiming = None;
        engine.tactics.clicks.last_mut().into_iter().for_each(|click| click.stays = false);
        if let Some(drawing) = &mut engine.tactics.drawing {
            drawing.key = name; // the key is held in the button's place
        }
    }
}
fn keys_of_the_hero(ui: &egui::Ui, engine: &mut Engine, at: Option<[f32; 2]>) {
    let all = engine_keys::pressed(ui.ctx());
    let queued = ui.input(engine_keys::queued) && !engine.tactics.walk.leads;
    if ui.ctx().wants_keyboard_input() || !ui.input(|i| i.focused) || engine_keys::capturing(ui.ctx()) {
        if engine.tactics.on_up.is_some() { let_go(engine); }
        return;
    }
    if engine.sandbox && !queued {
        for (_, act) in &all {
            if let Act::Slot(slot @ ("Stop" | "Hold")) = act {
                if let Some(k) = button_of(engine, slot).or_else(|| engine.tactics.card.iter().position(|b| b.slot == *slot)) {
                    press_button(engine, k, false);
                    return;
                }
            }
        }
    }
    if let Some(name) = engine.tactics.on_up.filter(|name| !ui.input(|input| engine_keys::held(input, name))) {
        engine.tactics.on_up = None;
        if engine.tactics.aiming.is_some() {
            cast_here(engine, Some(name), at, queued);
        }
    }
    let of_a_group = all.iter().any(|(_, act)| matches!(act, Act::Group(number) if engine.tactics.state.groups.iter().any(|group| group.number == *number)));
    for (name, act) in all {
        match act {
            _ if name == engine_keys::PAUSE => engine.send(if engine.playing { Command::Pause } else { Command::Play }),
            _ if name == engine_keys::CANCEL => {
                // with nothing to let go it gives the pointer back
                engine.tactics.walk.free |= engine.tactics.walk.mouse && engine.tactics.aiming.is_none() && engine.tactics.placing.is_none();
                let_go(engine)
            }
            Act::Jump => crate::engine_walk::leap(engine),
            Act::Follow => engine.rig.lock ^= true,
            _ if name == engine_keys::TERRAIN => crate::engine_map::turn_the_relief(engine),
            Act::Talents => engine.box_of_sand.turn_talents(),
            _ if !engine.sandbox => {}
            Act::Group(number) => drop(call_a_group(engine, number)),
            // the same key is a group's as long as he has it (0x8ab9e0 comes before the hero's buttons)
            Act::Slot(slot) if of_a_group && slot.starts_with("Active") => {}
            Act::Slot(slot) => cast(engine, name, slot, None, at, queued),
            Act::Quick(slot) => cast(engine, name, slot, Some(Cast::On), at, queued),
            Act::OnUp(slot) => cast(engine, name, slot, Some(Cast::OnUp), at, queued),
            Act::Own(slot) => press_on_itself(engine, slot, queued),
            Act::Talent(column) => crate::engine_hero::choose_talent(engine, column),
            Act::QuickTalents | Act::Table | Act::Center | Act::Walk => {}
        }
    }
    crate::animations::keys(engine);
}

/// The engine's picture in place of the client's own scene.
pub fn workspace(ui: &mut egui::Ui, rect: Rect, response: &egui::Response, app: &mut NativeApp) {
    crate::map_editor::begin(ui, app);
    crate::ar::hide::faces(ui.ctx(), app);
    crate::cooldowns::follow(ui.ctx(), app);
    crate::engine_walk::begin(ui, rect, app);
    if app.engine.as_ref().is_some_and(|engine| engine.stage == Stage::Running) {
        crate::engine_camera::go_on(ui, rect, response, app);
    }
    let controls_open = app.alone.busy() || engine_keys::capturing(ui.ctx());
    let hold = app.hold_right_mouse_move && !controls_open;
    let Some(engine) = &mut app.engine else { return };
    engine.tactics.right_is_down = hold && !engine.tactics.walk.leads && ui.input(|input| engine_keys::button_is_down(input, engine_keys::GO) && input.focused);
    go_on(engine);
    crate::engine_map::follow_camera(engine);
    engine.map.free_place = rect.max - Vec2::new(350.0, 340.0);
    let shown = engine.paint(ui, rect);
    // the client's buttons stand below the portraits
    let below = shown.map_or(rect, |(place, size)| {
        let portraits = engine.shared.talk.layout().portraits;
        Rect::from_min_max(Pos2::new(rect.min.x, rect.min.y.max(place.min.y + portraits / size.y * place.height())), rect.max)
    });
    if let Some((place, size)) = shown.filter(|_| engine.stage == Stage::Running && engine.loading.is_none()) {
        let pixel = |at: Pos2| {
            let part = (at - place.min) / place.size();
            [part.x * size.x, part.y * size.y]
        };
        let queued = ui.input(engine_keys::queued);
        let taken = crate::engine_lessons::in_the_picture(ui, response, engine, place, size) | crate::engine_map::in_the_picture(ui, response, engine, place, size);
        let edited = crate::map_editor::in_the_picture(ui, response, engine, place, size, taken);
        let here = response.hover_pos().filter(|at| place.contains(*at)).map(pixel);
        let taken = controls_open || taken | edited | (!edited && crate::engine_play::in_the_picture(ui, engine, here));
        if !edited && !controls_open {
            crate::engine_hero::in_the_picture(ui, engine, place, size);
        }
        crate::engine_room::in_the_picture(ui, engine, place, size);
        // the buttons' own names in the set of keys: a mouse in the left hand has them the other way round, but for the aim
        let aims = engine.tactics.aiming.is_some() || engine.tactics.placing.is_some() || engine.tactics.drawing.is_some();
        let [first, second] = if aims { [engine_keys::AIM, engine_keys::AIM_OVER] } else { [engine_keys::SELECT, engine_keys::GO] };
        for (button, name) in [(PointerButton::Primary, first), (PointerButton::Secondary, second)] {
            // at the press, not at the release
            let pressed = !taken && response.hovered() && ui.input(|input| engine_keys::button_went_down(input, name));
            if engine.tactics.walk.leads {
                if ui.input(|input| input.pointer.button_pressed(button)) && engine.tactics.walk.mouse {
                    if aims { click(engine, pixel(place.center()), button, false) } else if button == PointerButton::Primary { strike(engine, pixel(place.center())) }
                } else if pressed {
                    engine.tactics.walk.free = false; // the mouse is the head's again
                }
                continue;
            }
            if let Some(at) = response.hover_pos().filter(|at| pressed && engine.sandbox && place.contains(*at)) {
                click(engine, pixel(at), button, queued);
            }
        }
        let middle = engine.tactics.walk.mouse.then(|| place.center());
        let here = middle.or(response.hover_pos().filter(|at| place.contains(*at))).map(pixel);
        if controls_open {
            if engine.tactics.on_up.is_some() { let_go(engine); }
        } else if !edited {
            keys_of_the_hero(ui, engine, here);
        }
        let yaw = engine.rig.looks().unwrap_or_else(|| engine.shared.talk.cameras().shown.view().yaw);
        crate::engine_walk::go_on(ui, engine, yaw, controls_open);
        if let Some(held) = engine.tactics.held.filter(|held| held.asked.is_none()) {
            if let Some(at) = ui.input(|input| input.pointer.latest_pos()).filter(|at| place.contains(*at)) {
                let asked = Some(engine.ask(Ask::Under(pixel(at))));
                engine.tactics.held = Some(Held { asked, ..held });
            }
        }
        if let Some(drawing) = engine.tactics.drawing {
            let here = middle.or(ui.input(|input| input.pointer.latest_pos()));
            let held = ui.input(|input| drawing.key.map_or(engine_keys::button_is_down(input, engine_keys::AIM), |name| engine_keys::held(input, name)));
            let from = place.min + Vec2::new(drawing.at[0] / size.x, drawing.at[1] / size.y) * place.size();
            if !held {
                end_drawing(engine, here.map_or(drawing.at, pixel));
            } else if let Some(way) = here.map(|here| here - from).filter(|way| way.length() > 0.0) {
                ui.painter().with_clip_rect(place).arrow(from, way, egui::Stroke::new(3.0, Color32::WHITE));
            }
        }
        // the engine shows the reach, the shape and the target of what waits for its aim
        let waits = engine.tactics.drawing.map(|drawing| (drawing.button, true)).or(engine.tactics.aiming.map(|k| (k, false)));
        let button = waits.and_then(|(k, pressed)| Some((engine.tactics.card.get(k)?, pressed)));
        let with = button.map(|(button, pressed)| aim::Aim { player: engine.tactics.player, ability: button.ability.clone(), index: button.index, pressed });
        if engine.shared.talk.aim_over().is_some_and(|over| with.as_ref().is_some_and(|with| (with.player, &with.ability, with.index) == (over.player, &over.ability, over.index))) {
            let_go(engine);
        }
        engine.shared.talk.aim(with.filter(|_| engine.sandbox));
        engine.shared.talk.keys(engine_keys::for_the_engine());
        crate::engine_hero::quick_talents(ui, app, below);
        let Some(engine) = &mut app.engine else { return };
        if engine.tactics.walk.mouse {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            crate::engine_walk::cross(&ui.painter().with_clip_rect(place), place.center());
        }
        crate::engine_play::show_the_cursor(ui, response, app, place);
    } else {
        crate::engine_play::no_cursor();
    }
    let Some(engine) = &mut app.engine else { return };
    let loads = engine.loading.is_some();
    crate::loading::screen(ui, rect, engine);
    overlay(ui, rect, engine);
    if loads {
        return;
    }
    if engine.stage == Stage::Idle && engine.error.is_none() && engine.picture_size().is_none() {
        return crate::loading::waits(ui, rect, app);
    }
    if !app.alone.on() {
        crate::ui::camera_controls(ui, below, app);
    }
    crate::eyes::show(ui, below, app);
    crate::ar::moment::bar(ui.ctx(), app, rect);
    crate::ui::kit::free_place(ui.ctx(), Rect::from_min_max(below.min + egui::vec2(12.0, 12.0), below.max - egui::vec2(72.0, 12.0)));
}

/// What the engine is busy with, or why it does not go on.
fn overlay(ui: &egui::Ui, rect: Rect, engine: &Engine) {
    let line = |at: Pos2, text: &str, size: f32, color: Color32| {
        let galley = ui.painter().layout(text.to_owned(), FontId::proportional(size), color, rect.width() * 0.7);
        let place = Align2::CENTER_CENTER.anchor_size(at, galley.size());
        ui.painter().rect_filled(place.expand2(Vec2::new(14.0, 8.0)), 8.0, Color32::from_black_alpha(190));
        ui.painter().galley(place.min, galley, color);
    };
    let busy = match engine.stage {
        Stage::Starting => {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
            Some(crate::engine_view::comes().unwrap_or_else(|| "Движок запускается…".to_owned()))
        }
        Stage::Opening(0) => Some("Движок открывает матч…".to_owned()),
        Stage::Opening(percent) => Some(format!("Движок открывает матч… {percent}%")),
        _ => None,
    };
    if let Some(text) = &engine.error {
        line(rect.center(), text, 16.0, Color32::from_rgb(255, 150, 140));
    } else if let Some(text) = busy.filter(|_| engine.loading.is_none()) {
        line(rect.center(), &text, 16.0, Color32::WHITE);
    }
    if let Some((text, since)) = &engine.arena.said {
        if since.elapsed() < Duration::from_secs(6) {
            line(rect.center_bottom() - Vec2::new(0.0, 64.0), text, 14.0, Color32::WHITE);
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }
    if let Some((text, since)) = &engine.refused {
        if since.elapsed() < Duration::from_secs(3) {
            line(rect.center_bottom() - Vec2::new(0.0, 40.0), &format!("Приказ не принят: {text}"), 14.0, Color32::WHITE);
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }
}

/// `TANK_FIELD_AUTOMATION`: the same ways the mouse and the keys go.
///   engine open <replay> | engine sandbox <replay> | engine lead <player> | engine key <slot> | engine left|right <x> <y> (0..1 of the picture)
///   engine start (the sandbox without a replay)
///   engine do <line of live.rs, @N the hero of player N> | engine nth <player> <K-th hero by name> | engine grid (what the game answers
///   to clicks of every aimed ability, as lines GRID)
///   engine play | engine pause | engine speed <x> | engine tap <virtual key, hexadecimal> | engine panels <line>;<line>...
///   engine map picture|panel|window|top | engine hero (its panel to the game's place or away from it) | engine talents
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    match word {
        "open" | "sandbox" => {
            // $NAME: from the environment, for a path that is not to stand in a file
            let path = rest.strip_prefix('$').map(|name| std::env::var(name).map_err(|_| format!("no {name}"))).transpose()?;
            engine.open(std::path::Path::new(path.as_deref().unwrap_or(rest)), word == "sandbox")
        }
        "start" if !rest.is_empty() => engine.start_field(rest)?,
        "start" => engine.open_start(),
        "refresh" => engine.send(Command::Refresh { player: rest.parse().map_err(|_| "a player's number")? }),
        "lead" => lead(engine, rest.parse().map_err(|_| "a player's number")?)?,
        "key" => press(engine, rest, false),
        "talent" => crate::engine_hero::choose_talent(engine, rest.parse().map_err(|_| "a column")?),
        "left" | "right" => {
            let (x, y) = rest.split_once(' ').ok_or("x y")?;
            let size = engine.picture_size().ok_or("no picture yet")?;
            let at = [x.trim().parse::<f32>().map_err(|_| "x")? * size.x, y.trim().parse::<f32>().map_err(|_| "y")? * size.y];
            click(engine, at, if word == "left" { PointerButton::Primary } else { PointerButton::Secondary }, false);
        }
        // what the game says to a click of every ability that is aimed, in 6 x 4 places of the picture: `GRID` lines of the output
        "grid" => {
            let size = engine.picture_size().ok_or("no picture yet")?;
            let player = engine.tactics.player;
            let buttons = engine.tactics.card.iter().zip(&engine.tactics.state.buttons).filter(|(button, ready)| button.aims && ready.shown);
            let asks: Vec<_> = buttons.flat_map(|(button, _)| (0..24).map(move |k| (button, k))).map(|(button, k)| {
                let at = [((k % 6) as f32 + 0.5) / 6.0 * size.x, ((k / 6) as f32 + 0.5) / 4.0 * size.y];
                (format!("{} {},{} {}", button.slot, button.ability, button.index, if button.drawn { "drawn" } else { "" }), engine.ask(Ask::Click { at, player, ability: button.ability.clone(), index: button.index }))
            }).collect();
            let (shared, begun) = (engine.shared.clone(), Instant::now());
            std::thread::spawn(move || {
                let mut told: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
                for (name, ask) in asks {
                    let what = loop {
                        match shared.talk.told(ask) {
                            Some(Answer::Click(Ok(Target::Unit(_)))) => break "unit".to_owned(),
                            Some(Answer::Click(Ok(_))) => break "ground".to_owned(),
                            Some(Answer::Click(Err(why))) => break why,
                            Some(_) => break "?".to_owned(),
                            None if begun.elapsed() > Duration::from_secs(5) => break "no answer".to_owned(),
                            None => std::thread::sleep(Duration::from_millis(5)),
                        }
                    };
                    *told.entry(name).or_default().entry(what).or_default() += 1;
                }
                for (name, answers) in told {
                    println!("GRID {name} {answers:?}");
                }
            });
        }
        // a line of the engine's own (live.rs), `@N` for the unit of the hero of player N: `engine do vitals @6 1 100`, `@6,@2` for several
        "do" => {
            let one = |word: &str| match word.strip_prefix('@') {
                Some(player) => player.parse().ok().and_then(|player| hero_of_player(engine, player)).map(|tag| tag.to_string()).ok_or(format!("no hero of {player}")),
                None => Ok(word.to_owned()),
            };
            // `\t` for the tabs some of the lines have
            let words: Result<Vec<String>, String> = rest.split(' ').map(|word| if word.starts_with('@') { Ok(word.split(',').map(one).collect::<Result<Vec<_>, _>>()?.join(",")) } else { one(word) }).collect();
            engine.send(hots_play::play::live::read(&words?.join(" ").replace("\\t", "\t"))?);
        }
        "play" => engine.send(Command::Play),
        "pause" => engine.send(Command::Pause),
        "speed" => engine.send(Command::Speed(rest.parse().map_err(|_| "a number")?)),
        "panels" => engine.send(Command::Panels(rest.split(';').map(str::to_owned).collect())),
        "choose" => lead_from_here(engine, rest.parse().map_err(|_| "a player's number")?)?,
        // the hero of this number in the order of the names: `engine nth PLAYER K`
        "nth" => {
            let (player, k) = rest.split_once(' ').ok_or("player k")?;
            let mut all: Vec<_> = engine.tactics.heroes.as_ref().ok_or("not read yet")?.keys().filter(|kind| crate::hero_catalog::index_by_unit_type(kind) != 0).cloned().collect();
            all.sort();
            let kind = all.get(k.trim().parse::<usize>().map_err(|_| "k")?).ok_or("no more heroes")?;
            println!("GRID == {kind}");
            automation(engine, &format!("pick {player} {kind}"))?;
        }
        "pick" => {
            let (player, unit) = rest.split_once(' ').ok_or("a player's number and a hero's unit")?;
            pick(engine, player.parse().map_err(|_| "a player's number")?, crate::hero_catalog::index_by_unit_type(unit), None);
        }
        "skin" | "skins" => crate::engine_wardrobe::automation(engine, word, rest)?,
        "place" => {
            let (kind, player) = rest.split_once(' ').ok_or("a unit and a player's number")?;
            engine.tactics.placing = Some(Aim::Unit { kind: kind.to_owned(), player: player.parse().map_err(|_| "a player's number")? });
        }
        "box" => engine.box_of_sand.open ^= true,
        "room" => crate::engine_room::automation(engine, rest)?,
        "editor" => crate::map_editor::automation(engine, rest)?,
        "map" => crate::engine_map::automation(engine, rest)?,
        "hero" => engine.map.turn_the_hero(),
        "talents" => engine.box_of_sand.turn_talents(),
        "anim" => crate::animations::automation(engine, rest)?,
        "lesson" => crate::engine_lessons::automation(engine, rest)?,
        "lab" => crate::engine_lab::automation(engine, rest)?,
        "ar" => crate::ar::automation(engine, rest)?,
        "moment" => crate::ar::moment::automation(&engine.context().clone(), engine, &rest.split_whitespace().collect::<Vec<_>>())?,
        "eyes" => crate::eyes::automation(engine, rest)?,
        "tap" => {
            let key = u8::from_str_radix(rest, 16).map_err(|_| "a key's number")?;
            engine.send(Command::Key(key, true));
            engine.send(Command::Key(key, false));
        }
        _ => return Err(format!("engine {word}?")),
    }
    Ok(())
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
