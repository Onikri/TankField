//! The hands of a hero on our level above the game's best one (`MASTER`): what its think tree cannot do, because no node of it sees a missile or
//! the time between two shots. It is asked before every loop and goes by the match's state alone, so the match goes the same way again.
//!
//! - A missile that flies at a place and hits whom it meets (the effects say which) is stepped out of, when there is still the time for it.
//! - Between two shots a hero with a long reach keeps away from whom reaches less far.
//! - All of a side shoot at the same one, whom they can bring down the soonest, and leave a fight they are losing: home, and back when whole.
//! - One that hunts (`HUNTERS`) goes after the nearest of those marked as `PREY`, over the whole map; a hunter need not be on this level.
//!
//! - Its abilities it reads out of the data (whom they strike, how far, what they hold) and casts them where they strike; a side does not stun the same
//!   one twice at a time, and strikes first who is held.
//! - With nobody about to be fought it does what the captain has given it (captain.rs): a lane, a camp, a gank, the way to a fight.
//!
//! What it cannot read (a leap, a form, a trap) the game's own tree casts as ever. Meanwhile the hero carries a mark, and for the rest the tree of our
//! grounds lets it be (hots-formats/mind.rs, `GATE`).
use super::*;
use super::super::steady::{angle, long, sin_cos};
use crate::{call, callp};
use std::collections::HashMap;
#[path = "captain.rs"] pub mod captain;
#[path = "drill.rs"] pub mod drill;
#[path = "will.rs"] pub mod will;
#[path = "book.rs"] mod book;
#[path = "brain/kits.rs"] mod kits;
#[path = "brain/commitment.rs"] mod commitment;

unsafe fn kit(tag: u32, side: bool) -> Option<&'static kits::Kit> {
    if numbers(side).specialize <= 0.0 { return None }
    let name = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
    kits::get(&name)
}

const HANDS: &str = "TankFieldHands"; const RESTS: &str = "TankFieldRests";
const EFFECTS: u64 = 29; const WEAPONS_OF: u64 = 91; // c_gameCatalogEffect, c_gameCatalogWeapon
const WEAPON_IS: u32 = 0x205bc70; const PERIOD: u32 = 0x205bde0; const PERIOD_LEFT: u32 = 0x205be80; // &unit, from 1
const PASSABLE: u32 = 0x20660b0; // point (PointPathingPassable)
const ORDER_COMMAND: u32 = 0x20adf40; const COMMAND_ABILITY: u32 = 0x20addf0;
const SPEED: u64 = 18; // c_unitPropMovementSpeed
const SEES: u32 = 0x20e2650; // player, point (VisIsVisibleForPlayer)
const STATE: u32 = 0x2058580; const CLOAKED: u64 = 1; const NOT_SHOWN: u64 = 10; const INVULNERABLE: u64 = 8; // &unit, state (UnitTestState)
const SHIELDS: u64 = 8; const START: u32 = 0x20c4320; // player (PlayerStartLocation)
const A_SECOND: f32 = 16.0;
/// It looks so far ahead, in seconds; a missile further away can still be left by the tree's own steps.
const AHEAD: f32 = 1.0;
/// So much more room than the two radii.
const ROOM: f32 = 0.2;
/// A reach from which on a hero keeps its distance.
const LONG: f32 = 4.0;
const WAYS: usize = 16;
/// Nobody so near: it can call the way home.
const SAFE: f32 = 11.0;
/// A hunter further away than this from its prey rides.
const RIDES: f32 = 24.0;
pub const HUNTERS: &str = "TankFieldHunter"; pub const PREY: &str = "TankFieldPrey";

/// The missiles that hit whom they meet: the number of their type, and how far from their middle.
static mut SHOTS: Option<HashMap<u16, f32>> = None;
/// Where the missiles were a loop ago: no unit of theirs knows its own speed.
static mut WERE: Flown = (0, Vec::new());
type Flown = (u32, Vec<(u32, [f32; 2])>);
pub type Were = (Flown, captain::Memory, Vec<(u32, u32)>, Vec<(u32, u32)>, Vec<Way>, [u32; 16], will::Kept);
/// Whom one of ours is just about to stun or root, and until which loop that is awaited: the next one keeps his own for later.
static mut PROMISED: Vec<(u32, u32)> = Vec::new();
/// Who is held at this loop and for how long yet, asked once a loop.
static mut HELD: (u32, Vec<(u32, f32)>) = (0, Vec::new());
pub unsafe fn forget() {
    SENT = Vec::new();
    (SHOTS, FIGURES, THINGS, HOLDS, WERE) = (None, None, None, None, (0, Vec::new()));
    (PROMISED, HELD, HOMEWARD, KEPT) = (Vec::new(), (0, Vec::new()), Vec::new(), Vec::new());
    ASKED = [0; 16];
    will::forget();
    captain::forget()
}
pub unsafe fn keep() -> Were {
    ((*std::ptr::addr_of!(WERE)).clone(), captain::keep(), (*std::ptr::addr_of!(PROMISED)).clone(),
        (*std::ptr::addr_of!(HOMEWARD)).clone(), (*std::ptr::addr_of!(KEPT)).clone(), ASKED, will::keep())
}
pub unsafe fn put_back(were: Were) {
    WERE = were.0;
    captain::put_back(were.1);
    will::put_back(were.6);
    (PROMISED, HELD, HOMEWARD, KEPT, ASKED) = (were.2, (0, Vec::new()), were.3, were.4, were.5);
    IN_HAND = [0; 16];
    ADVICE = [const { None }; 16];
}
/// Which heroes heal, by their unit's name: out of the data, so it stays for good.
static mut HEALERS: Option<HashMap<String, bool>> = None;
const UNIT_TYPE: u32 = 0x20521f0; // &unit
unsafe fn heals(tag: u32) -> bool {
    let name = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
    let all: &'static mut Option<HashMap<String, bool>> = &mut *std::ptr::addr_of_mut!(HEALERS);
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(known) = all.get(&name) { return *known }
    let is = field(HEROES, name.strip_prefix("Hero").unwrap_or(&name), "ExpandedRole") == "Healer";
    all.insert(name, is);
    is
}
/// What the engine itself keeps for every hero that thinks (the tree's node IsInAOE reads it, 0x1cf7460): 25 cells each way around it, a byte of
/// how costly a cell is, and a bit for the cells where something is about to hurt.
struct Ground { corner: [i32; 2], cells: u64 }
impl Ground {
    unsafe fn of(u: u64) -> Option<Ground> {
        let mind = r64(u + 0x218);
        if mind == 0 { return None }
        let cells = r64(mind + 0xa8);
        (cells != 0).then(|| Ground { corner: [r32(cells) as i32, r32(cells + 4) as i32], cells: cells + 0x10 })
    }
    unsafe fn burns(&self, at: [f32; 2]) -> bool {
        let (x, y) = (at[0].floor() as i32 - self.corner[0], at[1].floor() as i32 - self.corner[1]);
        (0..25).contains(&x) && (0..25).contains(&y) && r8(self.cells + 2 * (y * 25 + x) as u64 + 1) & 1 != 0
    }
}
/// The numbers it plays by, each chosen by fights and whole matches against the game's best level (tools/aifight). PLAY_HANDS="name:value,...;..."
/// gives other ones for a comparison: the blue side's, then the red side's.
macro_rules! numbers {
    ($($(#[$what:meta])* $name:ident = $value:expr,)*) => {
        #[derive(Clone, Copy)]
        struct Numbers { $($(#[$what])* $name: f32,)* }
        const OWN: Numbers = Numbers { $($name: $value,)* };
        impl Numbers { fn set(&mut self, name: &str, value: f32) { match name { $(stringify!($name) => self.$name = value,)* _ => eprintln!("PLAY_HANDS: no number {name:?}") } } }
    };
}
numbers! {
    /// Goes home with less life than this.
    badly = 0.12,
    /// The game's own mind does not think for a hero in our hands (0: both give him orders).
    rules = 0.0,
    /// Our rules only advise, and nodes of ours in the hero's tree carry it out at their place among the game's own (0: orders past the tree).
    inside = 1.0,
    /// With `inside`: an ability we have aimed is cast at once, and the tree waits until it is done (0: at the place of our nodes in the tree, where the
    /// game's own branches come first: of 460 of them it took 249).
    casts_first = 1.0,
    /// Goes a way for so many loops before he turns round (0: as he thinks in that loop).
    holds = 8.0,
    /// Who is leaving a fight comes back only when it stands so much better than it had to for him to stay.
    firm = 0.4,
    /// Walks when the way home is broken off (0: orders it again on the spot).
    walks = 1.0,
    /// ... and comes back with so much.
    whole = 0.8,
    /// Leaves a fight when its side is worth so much less than theirs.
    fewer = 0.35,
    /// Every cell out of reach makes a target so much less worth it.
    nearer = 0.15,
    /// So much further than the arm of who fights hand to hand it keeps.
    arm = 3.5,
    /// What a cell within their reach costs.
    fear = 1.3,
    /// What a cell away from its own costs, beyond.
    mates = 0.1,
    /// ... so many.
    spread = 7.5,
    /// Below so much life it takes twice the care.
    weary = 0.3,
    /// Worth of a target each of ours who is at it already adds.
    focus = 0.3,
    /// A healer of theirs counts as having so much of its life.
    healer = 0.9,
    /// Dangerous ground is left (0: not).
    ground = 1.0,
    /// A healer stays so near to whom needs it.
    heals_from = 7.0,
    /// The captain does without, added up: 1 freezing, 2 camps, 4 ganks, 8 gathering, 32 a look at what is ready.
    without = 0.0,
    /// No ability at a wave with less mana than half of this.
    for_waves = 0.6,
    /// As `fear`, for those who fight hand to hand.
    melee_fear = 0.0,
    /// Worth of who is at our shooters, for those who stand in front of them.
    peel = 0.3,
    /// What a cell in front of who takes the blows costs.
    behind = 0.3,
    /// Each of theirs near a target makes it so much less worth it.
    alone = 0.1,
    /// It looks for a better place so many seconds of its way around.
    step = 0.4,
    /// Nobody further away from the middle of ours is gone after.
    chase = 7.0,
    /// Cells more than the reach of a hero that make a fight (0: whenever one of theirs is about).
    engaged = 0.0,
    /// What it has begun to cast nobody breaks off (1: only the way home, 0: nothing).
    keeps = 2.0,
    /// Its own abilities (0: the tree's alone).
    casts = 1.0,
    /// Below so much mana an ability needs a good target.
    reserve = 0.3,
    /// Heals who has less life than this.
    heals_below = 0.4,
    /// Aims so many seconds ahead of who runs, when the data do not tell how long its ability takes.
    lead = 0.15,
    /// ... and by the time it takes (arrives.tsv), but never further ahead than so many seconds: nobody in a fight keeps his way for longer
    /// (1500 casts measured with PLAY_AIMS, tools/aifight/README.md; 0: only `lead`).
    aims = 0.3,
    /// What strikes a place waits for who is held or cannot get out of it in time: so much of the way out he may make until it strikes (0: does not wait).
    sure = 0.0,
    /// One that is long in coming back waits for two of them, or one half dead.
    saves = 1.0,
    /// An ability takes so many minions at least.
    minions = 2.0,
    /// Heeds what the others of its side hold and have just cast.
    together = 1.0,
    /// As `engaged`, for who holds a lane.
    at_a_wave = 1.0,
    /// Strikes a hero who comes within reach of an ability also when it is no fight, with more mana than this (above 1: never).
    pokes = 9.0,
    /// Fills its quests: their abilities first, and at whoever comes by with more mana than this (0: does not look at them).
    quests = 0.35,
    /// ... and at waves with more than this (above 1: never).
    feeds = 0.4,
    /// Fetches what heals and what brings experience from so far.
    fetches = 9.0,
    /// Takes the talents of builds.tsv (0: the game's own builds for its AI).
    builds = 1.0,
    /// A wave of theirs that nobody of ours is at, so near to our wall, gets the one who is least needed elsewhere.
    covers = 20.0,
    /// Camps by who is made for them, and by as few as can, while every lane is held (0: only after a fight that was won).
    camps = 1.0,
    /// How much more a lane down which men they have hired come needs somebody.
    hired = 1.2,
    /// A camp is begun in quiet times only when it takes no longer than so many seconds.
    quick = 24.0,
    /// So many more of them than of ours down make the moment to go for camps and walls together.
    after = 2.0,
    /// A healer who stands alone goes to the others (2: is always with those who need him most).
    with_others = 0.0,
    /// Steps up so far to fill a quest with an ability that is ready.
    steps_up = 3.0,
    /// Who has just spent what carries him away is so much more worth it.
    spent = 0.2,
    /// Alone on their half of a lane with two of them or more nowhere to be seen: back to one's own half (0: stays).
    wary = 0.0,
    /// A talent tier ahead a fight is taken on with one of ours less.
    tier_up = 0.0,
    /// Escape before the next two seconds of fire can kill us.
    guard = 0.0,
    /// Do not cross the front alone into an unobserved rotation.
    escort = 0.0,
    /// Plan shared lane assignments and rotations.
    squad = 0.0,
    /// Plan around battlefield announcements.
    objectives = 0.0,
    /// Prefer the same reachable target for attacks and abilities.
    volley = 0.85,
    /// Keep a movement order against a competing tree order, in loops.
    smooth = 0.0,
    /// Keep a lane assignment through one wave, unless the wall needs help.
    rotation = 0.0,
    /// Send a pair to an available friendly camp before the next objective.
    timing = 0.0,
    /// Its abilities in a fight in the order of plans.tsv (0: as the data list them).
    combos = 0.0,
    /// Hero-specific fight priorities and spacing. Zero reproduces the generic rules.
    specialize = 1.0,
    /// Run each of the three lane bodies with its own tree and local danger check.
    vikings = 0.0,
    /// Break off unsupported dives before another attack cycle.
    disengage = 0.0,
    /// Who holds a lane alone and clears its waves fast, by plans.tsv, is wanted there by so much more (0: by his role alone).
    solo = 0.0,
    /// Away, holding back or in: what was learned from trials is gone by when it tells to bring so much more than the rules, in heroes' lives (0: the rules alone).
    will = 0.0,
    /// So many lanes have a man of their own, who stays with its waves as long as he can: a third of theirs fell with nobody of ours near, and their
    /// experience was lost (tools/aitrain/soak.py; 0: who is where is left to the game's own tree).
    keepers = 0.0,
    /// ... and one of them does not go to what the battlefield offers either when he is further from it than so many cells (0: he goes).
    stays = 0.0,
    // ---- the guide for tanks (book.rs)
    /// The red light: a talent tier behind, or with a healer without mana, a fight needs more of ours.
    red = 0.0,
    /// Under their towers a fight needs one more of ours, under ours one less.
    walls = 0.0,
    /// The tank stands so many cells before those who take a camp or an objective, on the way the others come, and does not hit the guards.
    anchor = 0.0,
    /// An objective is given up, for the lanes away from it, when they are a talent tier ahead or more than we are.
    concede = 0.0,
    /// Until the first objective is announced own camps are begun that take up to so many seconds.
    early = 0.0,
    /// Before the heroic abilities nobody who holds a lane alone is called to a fight.
    soaks = 0.0,
    /// In a retreat the tank goes last.
    rear = 0.0,
    /// What a cell away from his place between them and our shooters costs the tank.
    stands = 0.0,
    /// What a cell nearer than 3 to another one who fights hand to hand costs: one stun shall not take both.
    apart = 0.0,
    /// As `behind`, for healers (0: as the others).
    keeps_back = 0.0,
    /// What holds is so much more worth on who is at our shooters, and less on their tank.
    whom = 0.0,
    /// ... and on who is casting what decides a fight.
    breaks = 0.0,
    /// Four together and one alone on a lane at the edge, up to this talent tier (3: until the heroic abilities, 9: always).
    band = 0.0,
    /// So much is added to `fewer` far on their half: there he goes before it is one against three (1 with 0.35: 0.35 at the middle, 1.35 deep in it).
    deep = 0.0,
    /// ... and there every living foe who is not seen counts as so much of a foe.
    hidden = 0.0,
    /// The battlefield's own creatures, no mercenaries under a flag (the dead in the mines), are a hero's business when the map sends him there (0: he is
    /// called back to the lanes, and nobody of ours was in the mines: skulls 8 against 55).
    errands = 0.0,
    /// He is let to go for what is to be picked up when it is no further than so many cells.
    gathers = 10.0,
}
impl Numbers {
    fn shared(self) -> bool {
        self.guard > 0.0 || self.escort > 0.0 || self.squad > 0.0 || self.objectives > 0.0 || self.volley > 0.0 || self.timing > 0.0
    }
}
/// Asked for by the engine's thread only; `go_by` changes them between two matches.
static BOTH: std::sync::RwLock<Option<[Numbers; 2]>> = std::sync::RwLock::new(None);
fn read_numbers(text: &str) -> [Numbers; 2] {
    let mut both = [OWN; 2];
    for (side, text) in text.split(';').enumerate().take(2) {
        for (name, value) in text.split(',').filter_map(|x| x.split_once(':')) { both[side].set(name.trim(), number(value)) }
    }
    both
}
pub fn go_by(text: &str) { *BOTH.write().unwrap() = Some(read_numbers(text)) }
fn numbers(side: bool) -> Numbers {
    if let Some(both) = &*BOTH.read().unwrap() { return both[side as usize] }
    go_by(&std::env::var("PLAY_HANDS").unwrap_or_default());
    numbers(side)
}
fn number(text: &str) -> f32 { text.trim().parse().unwrap_or(0.0) }
unsafe fn shots() -> &'static HashMap<u16, f32> {
    let all: &'static mut Option<HashMap<u16, f32>> = &mut *std::ptr::addr_of_mut!(SHOTS);
    all.get_or_insert_with(|| {
        let mut by_name: HashMap<String, f32> = HashMap::new();
        // there are more effects than places for their names: each gives its own back
        for effect in names(EFFECTS) { given_back(|| {
            let ammo = field(EFFECTS, &effect, "AmmoUnit");
            // the others fly after a unit
            if ammo.is_empty() || !field(EFFECTS, &effect, "ImpactLocation.Value").ends_with("Point") { return }
            let mut searches = vec![field(EFFECTS, &effect, "SearchEffect")];
            for k in 0..4 {
                let behavior = field(UNITS, &ammo, &format!("BehaviorArray[{k}].Link"));
                if behavior.is_empty() { break }
                searches.push(field(BEHAVIORS, &behavior, "PeriodicEffect"));
            }
            let reach = searches.iter().filter(|s| !s.is_empty()).map(|s| reach_of(s, 3)).fold(0.0, f32::max);
            if reach > 0.0 { let known = by_name.entry(ammo).or_insert(0.0); *known = known.max(reach) }
        }) }
        if captain::says() { eprintln!("{} kinds of missiles hit whom they meet", by_name.len()) }
        let catalog = r64(r64(img(0x3388b18)) + 8 * (UNITS + 1));
        (0..r32(catalog + 0x90) as u64).map(|k| r64(r64(catalog + 0xa0) + 8 * k)).filter(|l| *l != 0).filter_map(|l| {
            let name = String::from_utf8_lossy(std::slice::from_raw_parts(r64(l + 8) as *const u8, r32(l + 0x10) as usize)).into_owned();
            by_name.get(&name).map(|reach| (r16(l + 0x40), *reach))
        }).collect()
    })
}
/// How far a search goes from its middle, also one that is a part of a set.
unsafe fn reach_of(effect: &str, deep: u8) -> f32 {
    let of = |name: &str| number(&field(EFFECTS, effect, name));
    let own = of("AreaArray[0].Radius").max(of("AreaArray[0].RectangleWidth").max(of("AreaArray[0].RectangleHeight")) / 2.0);
    if own > 0.0 || deep == 0 { return own }
    (0..6).map(|k| field(EFFECTS, effect, &format!("EffectArray[{k}]"))).take_while(|e| !e.is_empty()).map(|e| reach_of(&e, deep - 1)).fold(0.0, f32::max)
}

#[derive(Clone, Copy)]
struct Shot { red: bool, at: [f32; 2], way: [f32; 2], speed: f32, reach: f32 }
#[derive(Clone, Copy)]
struct Body { tag: u32, at: [f32; 2], radius: f32, part: f32, life: f32, reach: f32, heals: bool }
fn away(a: [f32; 2], b: [f32; 2]) -> f32 { long(a[0] - b[0], a[1] - b[1]) }
unsafe fn property(tag: u32, which: u64) -> f32 { native(UNIT_PROPERTY_IS, &[&(tag as u64) as *const u64 as u64, which, 1]) as i32 as f32 / 4096.0 }
/// Blue or red: the players 1 to 5 and 6 to 10, and the two sides' own ones behind them.
fn red(player: u8) -> Option<bool> { match player { 1..=5 | 11 => Some(false), 6..=10 | 12 => Some(true), _ => None } }

/// The first order's ability; nothing: the hero stands.
unsafe fn does(tag: u32) -> String {
    let cell = &(tag as u64) as *const u64 as u64;
    if native(ORDERS, &[cell]) == 0 { return String::new() }
    let order = passing(native(ORDER_IS, &[cell, 0]) as u64);
    if thing(order) == 0 { return String::new() }
    string(passing(native(COMMAND_ABILITY, &[passing(native(ORDER_COMMAND, &[order]) as u64)]) as u64) as u32)
}
/// The order as the game's scripts give one to a computer's unit.
unsafe fn give(tag: u32, ability: &str, target: Target) {
    let command = passing(native(ABILITY, &[text(ability), 0]) as u64);
    if command == 0 { return }
    let cell = &(tag as u64) as *const u64 as u64;
    let order = match target {
        Target::Point(at) => native(ORDER_POINT, &[command, point(at)]),
        Target::Unit(at) => native(ORDER_UNIT, &[command, &(at as u64) as *const u64 as u64]),
        Target::None => native(ORDER, &[command]),
        _ => return,
    } as u64;
    passing(order);
    if thing(order) != 0 { native(UNIT_ISSUE, &[cell, order, 0]); }
}

/// Between two shots, and until the next one, in seconds: the script's functions count both in loops.
unsafe fn period(cell: u64) -> f32 { native(PERIOD, &[cell, 1]) as i32 as f32 / 4096.0 / A_SECOND }
unsafe fn left(cell: u64) -> f32 { native(PERIOD_LEFT, &[cell, 1]) as i32 as f32 / 4096.0 / A_SECOND }

/// Who has begun the way home, and when. It takes 6 seconds (CastIntroTime of `Hearthstone`); broken off he walks for 3 from when he began.
static mut HOMEWARD: Vec<(u32, u32)> = Vec::new();
const HOME_TAKES: u32 = 96; const WALKS: u32 = 48;
/// The game thinks for a unit in 0x1cf1690 (manager, unit, its entry, ...), for a hero every fourth loop (the turns: 0x1cf11e0). Its orders go past
/// ours: a hero in our hands was sent there by one and back by the other. So for whom we have in hand it does not think at all, on any map. The node
/// `The hands are busy` of our maps (hots-formats/mind.rs) did not hold it back.
const THINKS: u32 = 0x1cf1690;
static mut THOUGHT: Option<&'static crate::rt::Port> = None;
/// By player: the hero that is in our hands in this loop.
static mut IN_HAND: [u32; 16] = [0; 16];
pub fn takes(p: &'static crate::rt::Port) -> Option<&'static crate::rt::Port> {
    if let Some(p) = drill::hears(p) { return Some(p) }
    let run = match p.rva { THINKS => { unsafe { THOUGHT = Some(p) } thinks as unsafe fn(&[u64]) -> u64 } NODE => { unsafe { OF_THE_GAME = Some(p) } node } _ => return None };
    Some(Box::leak(Box::new(crate::rt::Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
/// The node `FrontStructurePosition` (context, node, state, first time), which no tree of the game has. With these for its `LaneIndex` (node + 0xc,
/// a literal as it is) it is ours: one mind gives the orders then, the tree, and our rules stand in it as nodes.
const NODE: u32 = 0x1d600a0;
static mut OF_THE_GAME: Option<&'static crate::rt::Port> = None;
/// He is out of a missile's way, or casts what we have begun: the tree waits.
const BUSY: u32 = 101;
/// Is he to leave? (success) / he leaves / whatever else we want of him.
const LEAVES: u32 = 103; const LEAVE: u32 = 102; const DO: u32 = 104;
const FAILURE: u64 = 0; const SUCCESS: u64 = 1; const RUNNING: u64 = 0xffff_ffff;
/// What our rules advise a hero in this loop. `next` None: he goes on with what he was told.
struct Advice { busy: bool, flees: bool, next: Option<Next>, tag: u32, player: u8 }
static mut ADVICE: [Option<Advice>; 16] = [const { None }; 16];
/// By player: the loop in which his tree asked us last; and whose tree is being gone through now.
static mut ASKED: [u32; 16] = [0; 16];
static mut THINKING: usize = 0;
unsafe fn node(args: &[u64]) -> u64 {
    let what = r32(args[1] + 0xc);
    if !(BUSY..=DO).contains(&what) { return (OF_THE_GAME.unwrap().run)(args) }
    let player = THINKING & 15;
    if what == BUSY { ASKED[player] = super::super::LOOP }
    let slot = &mut *std::ptr::addr_of_mut!(ADVICE[player]);
    let Some(advice) = slot else { return FAILURE };
    match what {
        BUSY => if advice.busy { RUNNING } else { FAILURE },
        LEAVES => if advice.flees && !advice.busy { SUCCESS } else { FAILURE },
        _ if advice.busy || advice.flees != (what == LEAVE) => FAILURE,
        _ => {
            let (tag, next) = (advice.tag, advice.next.take());
            if who_says() { eprintln!("NODE {} {player} {what} {}", super::super::LOOP, match &next { None => "goes on", Some(Next::Go(_)) => "go", Some(_) => "other" }) }
            match next {
                // the game's own node takes him there (its child, HeroMoveToPoint): so the rest of the tree knows where he is going. With orders past it
                // the way home (Hearthlogic, HeroMoveOrGoalDestination) was thought out for where he had been going before
                Some(Next::Go(to)) if r8(args[1] + 6) > 0 => {
                    let at = r64(r64(args[0] + 0x18) + r32(args[1] + 0x14) as u64 * 8);
                    w32(at, (to[0] * 4096.0) as i32 as u32);
                    w32(at + 4, (to[1] * 4096.0) as i32 as u32);
                    child(args);
                }
                Some(next) => carry_out(tag, next),
                None => {}
            }
            RUNNING
        }
    }
}
/// The first child of a node is asked, as every node of the game does it (the end of 0x1d600a0).
unsafe fn child(args: &[u64]) -> u64 {
    let (all, own, state, first) = (args[0], args[1], args[2], args[3] as u8 as u64);
    let state = state + r16(own + 2) as u64;
    let its = r64(all) + r32(own + r8(own + 5) as u64 * 4) as u64;
    call!(0x2477ad0, all, its, state, first);
    let said = callp!(r64(r64(all + 0x50) + r16(its) as u64 * 8), all, its, state, first) as u32;
    if said != RUNNING as u32 { if first == 0 { w32(all + 0x20, 0xffff_ffff) } }
    else if r8(all + 0x70) == 0 { w8(all + 0x70, 1); w32(all + 0x28, (r16(its + 2) as u32).wrapping_sub(r32(all + 8)).wrapping_add(state as u32)) }
    said as u64
}
/// The tree of this player's hero has our nodes: it asked within the last two times it thought.
unsafe fn asks(player: u8) -> bool { let at = ASKED[player as usize & 15]; at != 0 && at <= super::super::LOOP && super::super::LOOP - at <= 9 }
unsafe fn carry_out(tag: u32, next: Next) {
    match next {
        Next::Go(to) => give(tag, "move", Target::Point(to)),
        Next::Shoot(foe) => if does(tag) != "attack" || target_of(tag) != foe { give(tag, "attack", Target::Unit(foe)) },
        Next::Wait => {}
        Next::Cast(ability, at) => give(tag, &ability, at),
        Next::Use(ability) => give(tag, ability, Target::None),
    }
}
unsafe fn thinks(args: &[u64]) -> u64 {
    let (unit, entry) = (args[1], args[2]);
    let player = r8(unit + 0x44) as usize;
    let n = numbers(red_side(player as u8));
    let viking = if n.vikings > 0.0 && (1..=10).contains(&player)
        && super::super::mind::ON_IT & (1 << player) != 0 {
        let path = r64(r64(entry));
        if path == 0 { None } else {
            std::ffi::CStr::from_ptr(path as *const _).to_str().ok().and_then(commitment::viking)
        }
    } else { None };
    super::super::mind::settle(args, viking.is_some());
    // who has a habit is led by it alone
    if player < 16 && drill::is_led(player as u8) { w32(entry + 0x18, 0); return 0 }
    let in_hand = player < 16 && IN_HAND[player] != 0 && IN_HAND[player] == r32(unit + 0x10);
    if let Some(kind) = viking {
        let tag = r32(unit + 0x10);
        let cell = &(tag as u64) as *const u64 as u64;
        if in_play(unit) && native(UNIT_ALIVE, &[cell]) as u8 != 0
            && matches!(does(tag).as_str(), "" | "attack" | "move" | "stop" | "holdPosition") {
            let me = body(tag);
            let p = player as u8;
            let side = red_side(p);
            let foes = heroes(Some(p), !side, me.at, 10.);
            let near = foes.iter().map(|f| gap(&me, f)).fold(f32::MAX, f32::min);
            if near < 8.5 {
                let friends = heroes(None, side, me.at, 9.).iter()
                    .filter(|o| o.tag != tag && o.part > 0.35 && fighter(p) != Some(o.tag)).count();
                if kind.retreat(me.part, near, foes.len(), friends) {
                    let to = home(p);
                    if away(me.at, to) > 5. {
                        who(p, "viking", &Next::Go(to));
                        give(tag, "move", Target::Point(to));
                        w32(entry + 0x18, 0);
                        if let Some(own) = super::super::mind::entry_of(args[0], tag) { w32(own + 0x18, 0) }
                        return 0
                    }
                }
            }
        }
    }
    if in_hand && (n.rules > 0.0 || n.smooth > 0.0 && !asks(player as u8)) {
        // as after a tree that has not run: nothing of it goes on
        w32(entry + 0x18, 0);
        if let Some(own) = super::super::mind::entry_of(args[0], r32(unit + 0x10)) { w32(own + 0x18, 0) }
        return 0;
    }
    // nor does it turn round who has just turned
    if player < 16 && !in_hand && kept(player as u8).is_some_and(|k| { let now = super::super::LOOP; now - k.last <= 1 && now - k.since < n.holds.max(n.smooth) as u32 }) { return 0 }
    if who_says() && (1..=10).contains(&player) { eprintln!("WHO {} {player} game", super::super::LOOP) }
    let before = std::mem::replace(&mut *std::ptr::addr_of_mut!(THINKING), player);
    let said = (THOUGHT.unwrap().run)(args);
    THINKING = before;
    said
}
/// PLAY_WHO=1: which rule leads a hero in every loop, and when the game's own mind does (tools/aifight/who.py).
fn who_says() -> bool { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *ON.get_or_init(|| std::env::var_os("PLAY_WHO").is_some()) }
fn who(player: u8, rule: &str, next: &Next) {
    if !who_says() { return }
    let what = match next { Next::Go(at) => format!("go {:.1} {:.1}", at[0], at[1]), Next::Shoot(foe) => format!("shoot {foe}"), Next::Wait => "wait".into(), Next::Use(a) => format!("use {a}"), Next::Cast(a, _) => format!("cast {a}") };
    eprintln!("WHO {} {player} {rule} {what}", unsafe { super::super::LOOP });
}
/// Before every loop, for the players whose heroes are on our level.
pub unsafe fn before(marks: &[(u8, String)]) {
    IN_HAND = [0; 16];
    ADVICE = [const { None }; 16];
    let with = |name: &str| marks.iter().filter(|m| m.1 == name).map(|m| m.0).collect::<Vec<_>>();
    let (masters, hunters, prey) = (with(MASTERS), with(HUNTERS), with(PREY));
    let mut players = [masters.as_slice(), hunters.as_slice()].concat();
    super::super::mind::ON_IT = masters.iter().fold(0, |all, p| all | 1 << p);
    players.sort_unstable();
    players.dedup();
    players.retain(|p| !drill::is_led(*p));
    if players.is_empty() { return }
    let shared = masters.iter().any(|p| numbers(red_side(*p)).shared());
    let sky = flying(if shared { None } else { masters.first().copied() });
    let views = [false, true].map(|side| {
        let player = masters.iter().copied().find(|p| red(*p) == Some(side))?;
        shared.then(|| sky.view(player))
    });
    if measures() { came() }
    if !masters.is_empty() {
        captain::plan(&masters, &sky, &views);
        if super::super::LOOP % 8 == 0 { for p in &masters { learn(*p) } }
    }
    for player in players {
        let view = views[red_side(player) as usize].as_ref().unwrap_or(&sky);
        step(player, masters.contains(&player), hunters.contains(&player).then_some(prey.as_slice()), view);
        if let Some(tag) = fighter(player) { if has(tag, HANDS) { IN_HAND[player as usize & 15] = tag } }
    }
}
unsafe fn step(player: u8, master: bool, hunts: Option<&[u8]>, sky: &Sky) {
    let (Some(tag), Some(side)) = (fighter(player), red(player)) else { return };
    let Ok(u) = there(tag) else { return };
    let cell = &(tag as u64) as *const u64 as u64;
    if native(UNIT_ALIVE, &[cell]) as u8 == 0 || !in_play(u) { return }
    let ability = does(tag);
    // what it casts it casts to the end
    if !matches!(ability.as_str(), "" | "move" | "attack" | "stop" | "holdPosition") {
        // begun by us it is not given over to the game's tree, whose next order would break it off; what the tree has begun stays with it
        if !(master && (numbers(side).keeps > 1.0 || numbers(side).keeps > 0.0 && ability == "Hearthstone")) { set(tag, HANDS, false) } else { advise(Advice { busy: true, flees: false, next: None, tag, player }) }
        return
    }
    let me = body(tag);
    if master { moved(player, &me) }
    let speed = property(tag, SPEED);
    if speed <= 0.5 { return set(tag, HANDS, false) }
    let n = numbers(side);
    if master { if let Some(to) = out_of(&sky.shots, side, me.at, me.radius, speed) { who(player, "missile", &Next::Go(to)); advise(Advice { busy: true, flees: false, next: None, tag, player }); set(tag, HANDS, true); return give(tag, "move", Target::Point(to)) } }
    let ground = Ground::of(u).filter(|_| numbers(side).ground > 0.0);
    if master { if let Some(to) = ground.as_ref().and_then(|g| out_of_the_fire(player, g, &me, side)) { who(player, "fire", &Next::Go(to)); advise(Advice { busy: true, flees: false, next: None, tag, player }); set(tag, HANDS, true); return give(tag, "move", Target::Point(to)) } }
    let foes = heroes(Some(player), !side, me.at, 16.0);
    let mut next = None;
    let ours = if master { heroes(None, side, me.at, 14.0) } else { Vec::new() };
    let mut rule = None;
    let will = if master { will::of(player, &me, &foes, &ours, side, sky) } else { Will::Rules };
    if master {
        next = captain::withdraw(player, &me, &foes, sky)
            .or_else(|| leave(player, &me, &foes, &ours, will));
        if next.is_none() && n.disengage > 0.0 && me.part < 0.54 && foes.len() >= 2 {
            let threats = foes.iter().filter(|f| gap(&me, f) < f.reach.max(4.) + 2.).count();
            let support = ours.iter().filter(|o| o.tag != tag && o.part > 0.35 && gap(&me,o) <= 7.).count();
            let finish = foes.iter().any(|f| f.part < 0.13 && gap(&me,f) <= me.reach);
            let unit = string(passing(native(UNIT_TYPE, &[cell]) as u64) as u32);
            if commitment::disengage(&unit, me.part, threats, support, finish) {
                let back = ours.iter().filter(|o| o.tag != tag && o.part > 0.4 && gap(&me,o) > 3.
                    && foes.iter().all(|f| gap(o,f) > 4.))
                    .min_by(|a,b| gap(&me,a).total_cmp(&gap(&me,b)));
                next = Some(Next::Go(back.map_or_else(|| home(player), |o| o.at)));
            }
        }
    }
    if let (None, Some(n)) = (rule, &next) { rule = Some("leave"); who(player, "leave", n) }
    let flees = next.is_some();
    if next.is_none() && master && captain::waiting(player, &me, &foes, &ours) {
        next = captain::work(player, u, &me, &foes, &ours, side, sky);
    }
    if next.is_none() && master && engaged(&me, &foes, &ours, if captain::holds_a_lane(player) { n.at_a_wave } else { n.engaged }) { next = cast(u, &me, &foes, &ours, side, sky).or_else(|| fight(&me, &foes, &ours, side, sky, ground.as_ref(), speed)) }
    if let (None, Some(n)) = (rule, &next) { rule = Some("fight"); who(player, "fight", n) }
    if next.is_none() && master && (numbers(side).pokes <= 1.0 || numbers(side).quests > 0.0) && !foes.is_empty() { next = cast_at(u, &me, &foes, &ours, side, sky, At::Passing) }
    if let (None, Some(n)) = (rule, &next) { rule = Some("passing"); who(player, "passing", n) }
    if next.is_none() && master && numbers(side).feeds <= 1.0 && numbers(side).quests > 0.0 { next = feed(u, &me, side, sky) }
    if let (None, Some(n)) = (rule, &next) { rule = Some("feed"); who(player, "feed", n) }
    if next.is_none() && master && numbers(side).steps_up > 0.0 && !foes.is_empty() { next = step_up(&me, &foes, &ours, side, sky) }
    if let (None, Some(n)) = (rule, &next) { rule = Some("step_up"); who(player, "step_up", n) }
    if next.is_none() && master { next = fetch(player, &me, &foes, &ours, side, sky) }
    if let (None, Some(n)) = (rule, &next) { rule = Some("fetch"); who(player, "fetch", n) }
    if next.is_none() && master { next = captain::work(player, u, &me, &foes, &ours, side, sky) }
    if let (None, Some(n)) = (rule, &next) { rule = Some("captain"); who(player, "captain", n) }
    if next.is_none() && (master || foes.is_empty()) { if let Some(prey) = hunts { next = hunt(&me, prey, side, sky) } }
    if let (None, Some(n)) = (rule, &next) { rule = Some("hunt"); who(player, "hunt", n) }
    if flees { if let Some(k) = kept(player) { k.left = super::super::LOOP } }
    if let (true, false, Some(Next::Go(to))) = (master, flees, &next) {
        if !captain::can_advance(player, &me, *to, &ours) && away(*to, me.at) < 14.0 {
            next = Some(Next::Wait);
        } else if too_soon(player, &me, *to, n.holds.max(n.smooth) as u32) {
            if who_says() { eprintln!("WHO {} {player} keeps {}", super::super::LOOP, rule.unwrap_or("-")) }
            advise(Advice { busy: false, flees: false, next: None, tag, player });
            return set(tag, HANDS, true)
        }
    }
    let Some(next) = next else { return set(tag, HANDS, false) };
    set(tag, HANDS, true);
    if master && n.smooth > 0.0 && matches!(next, Next::Wait) && ability == "move" {
        advise(Advice { busy: true, flees: false, next: None, tag, player });
        return give(tag, "stop", Target::None);
    }
    let first = numbers(side).casts_first > 0.0 && matches!(next, Next::Cast(..) | Next::Use(_));
    if master && first && asks(player) { advise(Advice { busy: true, flees: false, next: None, tag, player }) }
    if master && !first && numbers(side).inside > 0.0 && asks(player) { advise(Advice { busy: false, flees, next: Some(next), tag, player }) } else { carry_out(tag, next) }
}
unsafe fn advise(advice: Advice) { let player = advice.player as usize & 15; ADVICE[player] = Some(advice) }
/// How each hero on our level really moves, whoever sent him: his way, since when he goes it, and whether he was leaving a fight. Decided anew every
/// loop, two rules of about the same worth, or one of ours and the game's own mind, sent him there and back again.
#[derive(Clone, Copy)]
pub struct Way { player: u8, at: [f32; 2], way: [f32; 2], since: u32, last: u32, left: u32 }
static mut KEPT: Vec<Way> = Vec::new();
unsafe fn moved(player: u8, me: &Body) {
    let now = super::super::LOOP;
    let all: &mut Vec<Way> = &mut *std::ptr::addr_of_mut!(KEPT);
    // `last` may be this very loop: the heroes before him in it
    all.retain(|k| k.last <= now && now - k.last <= 16);
    let Some(k) = all.iter_mut().find(|k| k.player == player) else { return all.push(Way { player, at: me.at, way: [0.0; 2], since: 0, last: now, left: 0 }) };
    let far = away(k.at, me.at);
    if far > 0.05 && far < 2.0 {
        let way = [(me.at[0] - k.at[0]) / far, (me.at[1] - k.at[1]) / far];
        // against the way he set out on, not the one of the loop before: else he turns round in two steps unnoticed
        if way[0] * k.way[0] + way[1] * k.way[1] < 0.0 { (k.way, k.since) = (way, now) } else if now - k.since >= 8 { k.way = way }
        if k.way == [0.0; 2] { k.way = way }
    }
    (k.at, k.last) = (me.at, now);
}
unsafe fn kept(player: u8) -> Option<&'static mut Way> { (*std::ptr::addr_of_mut!(KEPT)).iter_mut().find(|k| k.player == player) }
/// He has turned round less than so many loops ago, and this would turn him round again: what he was told goes on. Who flees or steps out of a missile
/// or a fire is not asked.
unsafe fn too_soon(player: u8, me: &Body, to: [f32; 2], holds: u32) -> bool {
    kept(player).is_some_and(|k| super::super::LOOP - k.since < holds && (to[0] - me.at[0]) * k.way[0] + (to[1] - me.at[1]) * k.way[1] < 0.0)
}
unsafe fn target_of(tag: u32) -> u32 {
    let cell = &(tag as u64) as *const u64 as u64;
    if native(ORDERS, &[cell]) == 0 { return 0 }
    let order = passing(native(ORDER_IS, &[cell, 0]) as u64);
    if thing(order) == 0 { 0 } else { native(ORDER_AT, &[order]) }
}
fn gap(a: &Body, b: &Body) -> f32 { away(a.at, b.at) - a.radius - b.radius }
unsafe fn home(player: u8) -> [f32; 2] {
    let place = passing(native(START, &[player as u64]) as u64);
    [POINT_X, POINT_Y].map(|f| native(f, &[place]) as i32 as f32 / 4096.0)
}
/// Away home in time: hurt badly, or fewer than they are. A mark on the hero says that it is on its way to be healed.
use will::Will;
unsafe fn leave(player: u8, me: &Body, foes: &[Body], ours: &[Body], will: Will) -> Option<Next> {
    let rests = has(me.tag, RESTS);
    if !rests && matches!(will, Will::Hold | Will::In) { return None }
    let near = foes.iter().map(|f| gap(me, f)).fold(f32::MAX, f32::min);
    let count = |all: &[Body]| all.iter().map(|b| b.part.max(0.15)).sum::<f32>();
    let hurt = me.part < numbers(red_side(player)).badly && !foes.iter().all(|f| f.part < me.part * 0.8);
    let (share, unseen) = if numbers(red_side(player)).deep > 0.0 || numbers(red_side(player)).hidden > 0.0 { book::on_their_half(player, me.at) } else { (0.0, 0.0) };
    let fewer = !foes.is_empty() && count(ours) < (count(foes) + share * unseen * numbers(red_side(player)).hidden) * (numbers(red_side(player)).fewer + share * numbers(red_side(player)).deep) * if kept(player).is_some_and(|k| k.left > 0 && super::super::LOOP - k.left <= 16) { 1.0 + numbers(red_side(player)).firm } else { 1.0 };
    if rests && me.part >= numbers(red_side(player)).whole { set(me.tag, RESTS, false); return None }
    if !rests && hurt { set(me.tag, RESTS, true) }
    if !rests && !hurt && !fewer && will != Will::Go { return None }
    if numbers(red_side(player)).rear > 0.0 && fewer && !rests && !hurt { if let Some(next) = book::rearguard(me, foes, ours) { return Some(next) } }
    let to = home(player);
    if will == Will::Go && !rests && !hurt { return Some(if away(me.at, to) < 3.0 { Next::Wait } else { Next::Go(to) }) }
    if near > SAFE {
        if fewer && !rests && !hurt { return None } // out of their reach: what else there is to do
        // the way home was begun and broken off: he walks a while and tries again further on. Ordered over and over on the same spot he only
        // stood there, for a minute and a half at times
        let now = super::super::LOOP;
        let begun: &mut Vec<(u32, u32)> = &mut *std::ptr::addr_of_mut!(HOMEWARD);
        begun.retain(|b| b.1 <= now && now - b.1 < HOME_TAKES + WALKS);
        let broken = begun.iter().find(|b| b.0 == me.tag).is_some_and(|b| now > b.1 + 1 && now < b.1 + WALKS);
        if away(me.at, to) > 30.0 && !(broken && numbers(red_side(player)).walks > 0.0) {
            begun.retain(|b| b.0 != me.tag);
            begun.push((me.tag, now));
            return Some(Next::Use("Hearthstone"))
        }
    }
    if away(me.at, to) < 3.0 { return Some(Next::Wait) }
    Some(Next::Go(to))
}
unsafe fn has(tag: u32, name: &str) -> bool { marked(tag, name) }
unsafe fn set(tag: u32, name: &str, on: bool) { mark(tag, name, on) }
fn red_side(player: u8) -> bool { red(player) == Some(true) }
/// All there is on the ground but the heroes; of the missiles that hit whom they meet the way they have made since the loop before.
struct Sky { shots: Vec<Shot>, towers: Vec<(bool, [f32; 2], f32)>, creeps: Vec<Creep>, guards: Vec<Creep>, walls: Vec<Creep>, flags: Vec<(Option<bool>, [f32; 2])>, globes: Vec<(bool, [f32; 2])>, /* what heals; nobody's: for both */ regen: Vec<(Option<bool>, [f32; 2])>, /* what a hero's own doing left lying: whose, for his whole side */ loot: Vec<(u8, bool, [f32; 2])>, gates: Vec<Creep> }
/// What fights and is no hero: those who march for a side, the guards of a camp, a side's buildings.
#[derive(Clone, Copy)]
struct Creep { red: bool, hired: bool, tag: u32, at: [f32; 2], radius: f32, life: f32, reach: f32 }
impl Sky {
    unsafe fn view(&self, player: u8) -> Self {
        let side = red_side(player);
        let visible = |at| sees(player, at);
        Self {
            shots: self.shots.iter().copied().filter(|s| s.red == side || visible(s.at)).collect(),
            towers: self.towers.clone(),
            walls: self.walls.iter().copied().filter(|w| w.red == side || visible(w.at)).collect(),
            gates: self.gates.iter().copied().filter(|w| w.red == side || visible(w.at)).collect(),
            creeps: self.creeps.iter().copied().filter(|c| c.red == side || visible(c.at)).collect(),
            guards: self.guards.iter().copied().filter(|g| visible(g.at)).collect(),
            flags: self.flags.clone(),
            globes: self.globes.iter().copied().filter(|g| g.0 == side).collect(),
            regen: self.regen.iter().copied().filter(|g| g.0 == Some(side) || visible(g.1)).collect(),
            loot: self.loot.iter().copied().filter(|g| red(g.0) == Some(side)).collect(),
        }
    }
}
/// `eyes`: a player who knows of the other side's minions only what he sees.
unsafe fn flying(eyes: Option<u8>) -> Sky {
    let (known, mut now) = (shots(), Vec::new());
    let mut sky = Sky { shots: Vec::new(), towers: Vec::new(), creeps: Vec::new(), guards: Vec::new(), walls: Vec::new(), flags: Vec::new(), globes: Vec::new(), regen: Vec::new(), loot: Vec::new(), gates: Vec::new() };
    let were: &mut Flown = &mut *std::ptr::addr_of_mut!(WERE);
    for tag in tags() {
        let Ok(u) = there(tag) else { continue };
        let kind = r16((r64(if r8(u + 0x3a) & 4 != 0 { u + 0x20 } else { u + 0x18 }) & !0x1f) + 2);
        let player = r8(u + 0x44);
        let side = red(player);
        if let (Some(reach), Some(red)) = (known.get(&kind), side) {
            let at = place_of(tag);
            now.push((tag, at));
            if were.0 + 1 != super::super::LOOP { continue }
            let Some(before) = were.1.iter().find(|w| w.0 == tag).map(|w| w.1) else { continue };
            let far = away(at, before);
            if far > 0.05 { sky.shots.push(Shot { red, at, way: [(at[0] - before[0]) / far, (at[1] - before[1]) / far], speed: far * A_SECOND, reach: *reach }) }
            continue
        }
        if (1..=10).contains(&player) { if let Thing::Loot(all) = sort_of(kind, tag) { sky.loot.push((player, all, place_of(tag))) } continue }
        let what = sort_of(kind, tag);
        match (what, side) {
            (Thing::Flag, _) | (Thing::Sign, Some(_)) => { sky.flags.push((side, place_of(tag))); continue }
            (Thing::Sign, None) => continue,
            (Thing::Regen, side) => { sky.regen.push((side, place_of(tag))); continue }
            (Thing::Globe, side) => { if let Some(red) = side { sky.globes.push((red, place_of(tag))) } continue }
            _ => {}
        }
        if !in_play(u) { continue }
        let cell = &(tag as u64) as *const u64 as u64;
        if native(UNIT_ALIVE, &[cell]) as u8 == 0 { continue }
        let at = place_of(tag);
        let armed = native(WEAPONS, &[cell]) != 0;
        if !armed && what != Thing::Gate { continue }
        let creep = Creep { red: side == Some(true), hired: what == Thing::Hired, tag, at, radius: property(tag, RADIUS), life: property(tag, LIFE), reach: if armed { native(WEAPON_RANGE, &[cell, 1]) as i32 as f32 / 4096.0 } else { 0.0 } };
        if !armed { if side.is_some() && creep.life > 0.0 && native(STATE, &[cell, INVULNERABLE]) as u8 == 0 { sky.gates.push(creep) } continue }
        match side {
            None => if native(STATE, &[cell, INVULNERABLE]) as u8 == 0 { sky.guards.push(creep) },
            // what stands and shoots
            Some(red) if property(tag, SPEED) <= 0.0 => { sky.towers.push((red, at, creep.reach)); sky.walls.push(creep) }
            // what walks with them and stops a missile
            Some(red) => if eyes.is_none_or(|p| self::red(p) == Some(red) || sees(p, at)) { sky.creeps.push(creep) },
        }
    }
    *were = (super::super::LOOP, now);
    sky
}
/// What stands about and does not fight, by the names of the game's units.
#[derive(Clone, Copy, PartialEq)]
enum Thing {
    /// The flag of a camp, on which one stands when the guards are down, and the sign over it, which has the colour of who took it.
    Flag, Sign,
    /// The experience of a minion no hero killed himself: it lies there six seconds and flies to who is within `DRAWS` (gamelib.galaxy,
    /// ExperienceGlobeSpawn: the last blow of a hero gives it at once, from however far).
    Globe,
    /// Life and mana out of a wave, for who walks over it (RegenGlobe; RegenGlobeNeutral for either side).
    Regen,
    /// Lies there for the hero who made it so (the Butcher's meat, scrap, minerals), or for all of his side (a potion). These are the units of the
    /// heroes' data that are a StormPowerup, or a figment with a weapon that reaches for its own hero (unitdata: LeaderAlias, TacticalAIFilters).
    Loot(bool),
    /// Gates and wells: a wave goes no further before they are down.
    Gate,
    /// Who was won at a camp and marches down a lane; the giants among them shoot further than a tower.
    Hired, Else,
}
static mut THINGS: Option<HashMap<u16, Thing>> = None;
unsafe fn sort_of(kind: u16, tag: u32) -> Thing {
    let all: &'static mut Option<HashMap<u16, Thing>> = &mut *std::ptr::addr_of_mut!(THINGS);
    *all.get_or_insert_with(HashMap::new).entry(kind).or_insert_with(|| {
        let name = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
        if name.ends_with("CampCaptureBeacon") { Thing::Flag } else if name.starts_with("JungleCampIconUnit") { Thing::Sign }
        else if name == "ExperienceGlobeMinion" { Thing::Globe } else if name == "RegenGlobe" || name == "RegenGlobeNeutral" { Thing::Regen }
        else if name.starts_with("ButcherFreshMeat") || name == "TinkerSalvageScrap" || name == "ProbiusPhotonCannonGatherMineralsMineralPickup" { Thing::Loot(false) }
        else if name == "DeckardHealingPotion" || name == "DeckardLesserHealingPotion" || name == "AlexstraszaLifeblossomGiftOfLife" { Thing::Loot(true) } else if name.starts_with("TownGate") || name.starts_with("TownMoonwell") { Thing::Gate } else if name.starts_with("MercLaner") { Thing::Hired } else { Thing::Else }
    })
}
/// ExperienceGlobeMagnetSearch.
const DRAWS: f32 = 6.0;
unsafe fn body(tag: u32) -> Body {
    let cell = &(tag as u64) as *const u64 as u64;
    let reach = if native(WEAPONS, &[cell]) == 0 { 0.0 } else { native(WEAPON_RANGE, &[cell, 1]) as i32 as f32 / 4096.0 };
    Body { tag, at: place_of(tag), radius: property(tag, RADIUS), part: property(tag, LIFE_PART) / 100.0, life: property(tag, LIFE) + property(tag, SHIELDS), reach, heals: heals(tag) }
}
/// Whether a side sees a place, asked of this player of it. The one in the watcher's seat (player 1) is shown everything, so another of his side
/// answers for him: they share what they see.
unsafe fn sees(player: u8, at: [f32; 2]) -> bool {
    let player = if player == 1 { (2..=5u8).find(|p| red(*p) == red(1) && fighter(*p).is_some()).unwrap_or(1) } else { player };
    native(SEES, &[player as u64, point(at)]) as u8 != 0
}
/// The heroes of a side near a place; `seen`: only those this player sees.
unsafe fn heroes(seen: Option<u8>, side: bool, at: [f32; 2], far: f32) -> Vec<Body> {
    (1..=10u8).filter(|p| red(*p) == Some(side)).filter_map(|p| {
        let tag = fighter(p)?;
        let (u, cell) = (there(tag).ok()?, &(tag as u64) as *const u64 as u64);
        let place = place_of(tag);
        if away(place, at) > far || !in_play(u) || native(UNIT_ALIVE, &[cell]) as u8 == 0 { return None }
        if let Some(player) = seen {
            if [CLOAKED, NOT_SHOWN].iter().any(|s| native(STATE, &[cell, *s]) as u8 != 0) || !sees(player, place) { return None }
            if native(STATE, &[cell, INVULNERABLE]) as u8 != 0 { return None }
        }
        Some(body(tag))
    }).collect()
}
/// How much room is left between a hero that goes this way and a missile when they are nearest to one another: less than nothing is a hit.
fn room(shot: &Shot, at: [f32; 2], way: [f32; 2], speed: f32, own: f32) -> Option<f32> {
    let reach = shot.reach + own + ROOM;
    let along = (at[0] - shot.at[0]) * shot.way[0] + (at[1] - shot.at[1]) * shot.way[1];
    if along < -reach || along - reach > shot.speed * AHEAD { return None } // it has gone by, or is far
    let mut least = f32::MAX;
    let steps = (((along + reach) / shot.speed).clamp(0.0, AHEAD) * A_SECOND).ceil() as u32 + 1;
    for k in 0..=steps {
        let t = k as f32 / A_SECOND;
        let (h, m) = ([at[0] + way[0] * speed * t, at[1] + way[1] * speed * t], [shot.at[0] + shot.way[0] * shot.speed * t, shot.at[1] + shot.way[1] * shot.speed * t]);
        least = least.min(away(h, m) - reach);
    }
    Some(least)
}
/// Where to, when one of them would hit: the way that leaves the most room. Nothing when none would, or when it cannot be escaped any more.
unsafe fn out_of(shots: &[Shot], side: bool, at: [f32; 2], own: f32, speed: f32) -> Option<[f32; 2]> {
    let least = |way: [f32; 2], speed: f32| shots.iter().filter(|s| s.red != side).filter_map(|s| room(s, at, way, speed, own)).fold(f32::MAX, f32::min);
    if least([0.0, 0.0], 0.0) >= 0.0 { return None }
    let mut best: Option<(f32, [f32; 2])> = None;
    for k in 0..WAYS {
        let turn = k as f32 / WAYS as f32 * std::f32::consts::TAU;
        let way = way_of(turn);
        let left = least(way, speed);
        if left > 0.0 && best.map_or(true, |b| left > b.0) && is_free(at, way, 1.5) { best = Some((left, way)) }
    }
    best.map(|(_, way)| [at[0] + way[0] * 2.5, at[1] + way[1] * 2.5])
}
unsafe fn is_free(at: [f32; 2], way: [f32; 2], far: f32) -> bool { native(PASSABLE, &[point([at[0] + way[0] * far, at[1] + way[1] * far])]) as u8 != 0 }

enum Next { Go([f32; 2]), Shoot(u32), Wait, Use(&'static str), Cast(String, Target) }
/// The nearest place out of what is about to hurt here; of several as near the one further from who is nearest.
unsafe fn out_of_the_fire(player: u8, ground: &Ground, me: &Body, side: bool) -> Option<[f32; 2]> {
    if !ground.burns(me.at) { return None }
    let foes = heroes(Some(player), !side, me.at, 12.0);
    for far in [1.5f32, 2.5, 3.5, 5.0, 7.0] {
        let best = ways().map(|way| [me.at[0] + way[0] * far, me.at[1] + way[1] * far]).filter(|to| !ground.burns(*to) && native(PASSABLE, &[point(*to)]) as u8 != 0)
            .map(|to| (foes.iter().map(|f| away(f.at, to)).fold(20.0, f32::min), to)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, to)) = best { return Some(to) }
    }
    None
}
fn ways() -> impl Iterator<Item = [f32; 2]> { (0..WAYS).map(|k| { let turn = k as f32 / WAYS as f32 * std::f32::consts::TAU; way_of(turn) }) }
/// The way of an angle, the same on every computer (steady.rs).
fn way_of(turn: f32) -> [f32; 2] { let (sin, cos) = sin_cos(turn); [cos, sin] }
/// What an ability strikes, as its own data tell it: the figure under the mouse and whom it takes.
#[derive(Clone, Copy, Debug)]
enum Figure { Line { long: f32, wide: f32 }, Cone { long: f32, arc: f32 }, Circle { range: f32, radius: f32 }, Unit { range: f32 }, Around { radius: f32 } }
#[derive(Clone, Copy, Debug)]
struct Strike { figure: Figure, big: bool, helps: bool, first: bool, holds: f32, /* from who is struck to others so near to him */ jumps: f32 }
static mut FIGURES: Option<HashMap<String, Option<Strike>>> = None;
const ABILITIES_OF: u32 = 0x2048180; const ABILITY_OF: u32 = 0x20483e0; // &unit; &unit, from 1 (UnitAbilityCount, UnitAbilityGet)
const VELOCITY: u32 = 0x2052280; // &unit
/// So long until the next one of its kind makes it one for a good moment only.
const RARE: f32 = 35.0;
unsafe fn strike(ability: &str) -> Option<Strike> {
    let all: &'static mut Option<HashMap<String, Option<Strike>>> = &mut *std::ptr::addr_of_mut!(FIGURES);
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(known) = all.get(ability) { return *known }
    let found = read_strike(ability);
    all.insert(ability.to_owned(), found);
    found
}
/// `all of these;none of those`: it is for the other side's heroes.
fn for_foes(filter: &str) -> bool {
    let (all, none) = filter.split_once(';').unwrap_or((filter, ""));
    let none: Vec<&str> = none.split(',').map(str::trim).collect();
    none.contains(&"Ally") && !none.contains(&"Enemy") && !none.contains(&"Heroic") && !all.split(',').any(|a| matches!(a.trim(), "Ally" | "Player" | "Self" | "Structure" | "Minion" | "Summoned" | "Missile"))
}
/// ... or for those of one's own.
fn for_friends(filter: &str) -> bool {
    let (all, none) = filter.split_once(';').unwrap_or((filter, ""));
    let none: Vec<&str> = none.split(',').map(str::trim).collect();
    none.contains(&"Enemy") && !none.contains(&"Ally") && !none.contains(&"Heroic") && !all.split(',').any(|a| matches!(a.trim(), "Structure" | "Minion" | "Summoned" | "Missile" | "Dead"))
}
unsafe fn read_strike(ability: &str) -> Option<Strike> {
    let of = |name: &str| field(ABILITIES, ability, name);
    // what carries the hero itself away stays with the tree: it looks where to
    if ["Travel", "Chase", "Mount", "Dismount", "TargetAcrossMapPlane"].iter().any(|c| of(&format!("AbilityCategories[{c}]")) == "1") || is_drawn(ability) { return None }
    let wait = number(&of("Cost[0].Cooldown.TimeUse")).max(number(&of("Cost[0].Charge.TimeUse")));
    // what is always at hand is no ability to be saved or spent, and a leap of its own stays with the tree
    if wait <= 0.0 || carries(&of("Effect[0]"), 5) { return None }
    let range = number(&of("Range[0]"));
    let cursor = of("CursorEffect[0]");
    let figure = if cursor.is_empty() {
        let filter = of("TargetFilters[0]");
        if range <= 0.0 && class(ABILITIES, ability) == INSTANT {
            // around itself, at once
            let radius = strikes_around(&of("Effect[0]"), 4);
            return (radius > 0.0 && radius < 12.0).then_some(Strike { figure: Figure::Around { radius }, big: wait >= RARE, helps: false, first: false, holds: holding(&of("Effect[0]"), 6), jumps: 0.0 })
        }
        if range <= 0.0 || range > 30.0 { return None }
        if for_friends(&filter) { return Some(Strike { figure: Figure::Unit { range }, big: wait >= RARE, helps: true, first: false, holds: 0.0, jumps: 0.0 }) }
        if !for_foes(&filter) { return None }
        Figure::Unit { range }
    } else {
        let e = |name: &str| field(EFFECTS, &cursor, name);
        if !for_foes(&e("SearchFilters")) { return None }
        let area = |name: &str| number(&e(&format!("AreaArray[0].{name}")));
        let (radius, arc, wide, high) = (area("Radius"), area("Arc"), area("RectangleWidth"), area("RectangleHeight"));
        if range > 0.0 && range <= 30.0 { Figure::Circle { range, radius: radius.max(wide / 2.0).max(0.5) } }
        else if radius > 0.0 && arc > 0.0 && arc < 360.0 { Figure::Cone { long: radius, arc: arc.to_radians() } }
        else if high > 4.0 { Figure::Line { long: high, wide } }
        else {
            let long = flies(&of("Effect[0]"), 5);
            if long <= 0.0 { return None }
            Figure::Line { long, wide: wide.max(radius * 2.0) }
        }
    };
    Some(Strike { figure, big: wait >= RARE, helps: false, first: number(&field(EFFECTS, &cursor, "AreaArray[0].MaxCount")) == 1.0, holds: holding(&of("Effect[0]"), 6), jumps: if matches!(figure, Figure::Unit { .. }) { jumps(&of("Effect[0]"), 9) } else { 0.0 } })
}
/// For how many seconds a behavior keeps who has it from going away or doing anything, by the categories the data gives it.
static mut HOLDS: Option<HashMap<String, f32>> = None;
unsafe fn holds(behavior: &str) -> f32 {
    let all: &'static mut Option<HashMap<String, f32>> = &mut *std::ptr::addr_of_mut!(HOLDS);
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(known) = all.get(behavior) { return *known }
    let is = ["Stun", "DebuffRoot", "Sleeping"].iter().any(|c| field(BEHAVIORS, behavior, &format!("BehaviorCategories[{c}]")) == "1");
    let long = if is { number(&field(BEHAVIORS, behavior, "Duration")).max(0.25) } else { 0.0 };
    all.insert(behavior.to_owned(), long);
    long
}
/// The conditions of the game's data that every living hero of the other side meets, as long as nothing makes him unstoppable.
const ANY_HERO: [&str; 10] = ["TargetNotUnstoppable", "NotStructure", "NotStructureTarget", "TargetIsHero", "TargetNotDead", "TargetNotDeadOrUnstoppable", "TargetNotInvulnerable", "TargetIsEnemy", "NotSummonedUnit", "TargetIsNotAMonster"];
/// The longest of those an effect gives to whom it strikes.
unsafe fn holding(effect: &str, deep: u8) -> f32 {
    if effect.is_empty() { return 0.0 }
    let of = |name: &str| field(EFFECTS, effect, name);
    let behavior = of("Behavior");
    if !behavior.is_empty() {
        // given on a condition (a talent, a building, a minion) it cannot be counted on against a hero
        let sure = (0..6).map(|k| of(&format!("ValidatorArray[{k}]"))).take_while(|v| !v.is_empty()).all(|v| ANY_HERO.contains(&v.as_str()) || *v == format!("{effect}TargetFilters"));
        return if sure && of("WhichUnit.Value") != "Caster" { holds(&behavior) } else { 0.0 }
    }
    // one that looks for whom to strike looks for heroes, or it is not for them; the other kinds have no filter of their own
    let filter = if of("AreaArray[0].Effect").is_empty() { String::new() } else { of("SearchFilters") };
    if deep == 0 || !filter.is_empty() && !for_foes(&filter) { return 0.0 }
    let mut next = parts(effect);
    next.extend(["ImpactEffect", "SearchEffect", "AreaArray[0].Effect"].iter().map(|n| of(n)));
    next.iter().map(|e| holding(e, deep - 1)).fold(0.0, f32::max)
}
/// How long somebody is held yet: what lies on him, or what one of ours has just sent him.
unsafe fn held(tag: u32) -> f32 {
    let now = super::super::LOOP;
    let known: &mut (u32, Vec<(u32, f32)>) = &mut *std::ptr::addr_of_mut!(HELD);
    if known.0 != now { *known = (now, Vec::new()) }
    let sent = (*std::ptr::addr_of!(PROMISED)).iter().filter(|p| p.0 == tag && p.1 > now).map(|p| (p.1 - now) as f32 / A_SECOND).fold(0.0, f32::max);
    if let Some(k) = known.1.iter().find(|k| k.0 == tag) { return k.1.max(sent) }
    let cell = &(tag as u64) as *const u64 as u64;
    let long = (1..=native(BEHAVIORS_ON, &[cell]) as u64).map(|k| given_back(|| {
        let name = string(passing(native(BEHAVIOR_ON, &[cell, k]) as u64) as u32);
        if holds(&name) > 0.0 { native(BEHAVIOR_LEFT, &[cell, text(&name)]) as i32 as f32 / 4096.0 } else { 0.0 }
    })).fold(0.0, f32::max);
    known.1.push((tag, long));
    long.max(sent)
}
const BEHAVIORS_ON: u32 = 0x2049ea0; const BEHAVIOR_ON: u32 = 0x204a930; const BEHAVIOR_LEFT: u32 = 0x204a450; // &unit (UnitBehaviorCountAll); &unit, from 1 (UnitBehaviorGet); &unit, name (UnitBehaviorDuration)
const COOLDOWN: u32 = 0x204f910; // &unit, link (UnitGetCooldown)
/// Of the abilities of a hero that decide a fight, those with a long wait and those that hold: how many it has, and how many lie ready
/// (libCore_gf_IsAbilityOnCooldown asks the same way).
unsafe fn weighty(tag: u32) -> (usize, usize) {
    let cell = &(tag as u64) as *const u64 as u64;
    let (mut all, mut ready) = (0, 0);
    for k in 1..=native(ABILITIES_OF, &[cell]) as u64 { given_back(|| {
        let ability = string(passing(native(ABILITY_OF, &[cell, k]) as u64) as u32);
        let Some(strike) = strike(&ability) else { return };
        if !strike.big && strike.holds <= 0.0 { return }
        all += 1;
        if native(COOLDOWN, &[cell, text(&field(ABILITIES, &ability, "Cost[0].Cooldown.Link"))]) as i32 <= 0 { ready += 1 }
    }) }
    (all, ready)
}
/// What carries him away, a leap or a dash, he has spent: it lies there for some seconds yet.
unsafe fn gone(tag: u32) -> bool {
    static mut ESCAPES: Option<HashMap<String, bool>> = None;
    let all: &'static mut Option<HashMap<String, bool>> = &mut *std::ptr::addr_of_mut!(ESCAPES);
    let all = all.get_or_insert_with(HashMap::new);
    let cell = &(tag as u64) as *const u64 as u64;
    let (mut has, mut ready) = (false, false);
    for k in 1..=native(ABILITIES_OF, &[cell]) as u64 { given_back(|| {
        let ability = string(passing(native(ABILITY_OF, &[cell, k]) as u64) as u32);
        let is = *all.entry(ability.clone()).or_insert_with(|| {
            let of = |name: &str| field(ABILITIES, &ability, name);
            number(&of("Cost[0].Cooldown.TimeUse")).max(number(&of("Cost[0].Charge.TimeUse"))) > 3.0 && of("AbilityCategories[Travel]") != "1" && (of("AbilityCategories[Escape]") == "1" || of("AbilityCategories[Chase]") == "1" || carries(&of("Effect[0]"), 5))
        });
        if !is { return }
        has = true;
        if native(COOLDOWN, &[cell, text(&field(ABILITIES, &ability, "Cost[0].Cooldown.Link"))]) as i32 <= 0 { ready = true }
    }) }
    has && !ready
}
/// The parts of an effect that is made of others.
unsafe fn parts(effect: &str) -> Vec<String> {
    let of = |name: &str| field(EFFECTS, effect, name);
    let mut all: Vec<String> = (0..6).map(|k| of(&format!("EffectArray[{k}]"))).take_while(|e| !e.is_empty()).collect();
    all.extend(["InitialEffect", "PeriodicEffectArray[0]", "FinalEffect", "CaseDefault"].iter().map(|n| of(n)).filter(|e| !e.is_empty()));
    all
}
const TELEPORT: u32 = 36; // c_classIdCEffectTeleport
const INSTANT: u32 = 8; // c_classIdCAbilEffectInstant
/// How far from who is struck an effect goes on to others of his side.
unsafe fn jumps(effect: &str, deep: u8) -> f32 {
    if effect.is_empty() { return 0.0 }
    let of = |name: &str| field(EFFECTS, effect, name);
    let radius = number(&of("AreaArray[0].Radius"));
    if radius > 0.0 { return if for_foes(&of("SearchFilters")) && matches!(of("ImpactLocation.Value").as_str(), "TargetPoint" | "TargetUnit" | "TargetUnitOrPoint") { radius } else { 0.0 } }
    if deep == 0 { return 0.0 }
    let mut next = parts(effect);
    next.push(of("ImpactEffect"));
    next.iter().map(|e| jumps(e, deep - 1)).find(|r| *r > 0.0).unwrap_or(0.0)
}
/// How far around who casts it an effect looks for those of the other side.
unsafe fn strikes_around(effect: &str, deep: u8) -> f32 {
    if effect.is_empty() { return 0.0 }
    let of = |name: &str| field(EFFECTS, effect, name);
    let radius = number(&of("AreaArray[0].Radius"));
    if radius > 0.0 { return if for_foes(&of("SearchFilters")) { radius } else { 0.0 } }
    if deep == 0 { 0.0 } else { parts(effect).iter().map(|e| strikes_around(e, deep - 1)).fold(0.0, f32::max) }
}
unsafe fn class(catalog: u64, entry: &str) -> u32 { native(CLASS, &[catalog, text(entry)]) }
unsafe fn carries(effect: &str, deep: u8) -> bool {
    !effect.is_empty() && (class(EFFECTS, effect) == TELEPORT || deep > 0 && parts(effect).iter().any(|e| carries(e, deep - 1)))
}
/// How far the missile goes that this effect sends off.
unsafe fn flies(effect: &str, deep: u8) -> f32 {
    if effect.is_empty() { return 0.0 }
    let of = |name: &str| field(EFFECTS, effect, name);
    let mut own = number(&of("ImpactLocation.ProjectionDistanceScale"));
    // or it is sent to places laid out ahead of who casts it
    if own <= 0.0 && matches!(of("WhichLocation.Value").as_str(), "CasterPoint" | "SourcePoint" | "OriginPoint") {
        own = (0..24).map(|k| of(&format!("PeriodicOffsetArray[{k}].Y"))).take_while(|y| !y.is_empty()).map(|y| -number(&y)).fold(0.0, f32::max);
    }
    if deep == 0 { return own }
    parts(effect).iter().map(|e| flies(e, deep - 1)).fold(own, f32::max)
}
/// An ability that strikes them and lies ready is not kept for later while a fight is on; one that is long in coming back waits for two of them or one half dead.
unsafe fn cast(u: u64, me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky) -> Option<Next> { cast_at(u, me, foes, ours, side, sky, At::Fight) }
/// The same at minions and guards: only what takes three of them at once, or a guard worth it, and only as long as there is mana to spare.
unsafe fn clear(u: u64, me: &Body, creeps: &[Body], side: bool, sky: &Sky) -> Option<Next> {
    if property(me.tag, 6) > 0.0 && property(me.tag, ENERGY_PART) < numbers(side).for_waves * 50.0 { return None }
    cast_at(u, me, creeps, &[], side, sky, At::Creeps)
}
/// What an ability is cast at: the heroes of a fight, minions and guards, or a hero who only comes by.
#[derive(Clone, Copy, PartialEq)] enum At { Fight, Creeps, Passing, /* a wave, for a quest that counts it */ Feeding }
/// What is known of how each hero is played (tools/aitrain/plans.py, out of open guides): the order of his abilities in a fight, whether he holds a
/// lane alone, whether he clears waves fast.
struct Plan { order: Vec<&'static str>, alone: bool, clears: bool }
static PLANS: std::sync::LazyLock<HashMap<&str, Plan>> = std::sync::LazyLock::new(|| include_str!("plans.tsv").lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
    let mut w = l.split('\t');
    Some((w.next()?, Plan { order: w.next()?.split(',').filter(|a| *a != "-").collect(), alone: w.next()? == "1", clears: w.next()? == "1" }))
}).collect());
unsafe fn plan(tag: u32) -> Option<&'static Plan> {
    let name = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
    PLANS.get(name.strip_prefix("Hero").unwrap_or(&name))
}
/// The quests of the heroes, out of the game's data (tools/aifight/quests.py): what counts, whom to strike, with what.
static QUESTS: std::sync::LazyLock<Vec<(&str, &str, Vec<&str>)>> = std::sync::LazyLock::new(|| include_str!("quests.tsv").lines().filter_map(|l| { let mut w = l.split('\t'); Some((w.next()?, w.next()?, w.next()?.split(',').collect())) }).collect());
const TOKENS: u32 = 0x2051dc0; // &unit, token (UnitGetTokenCount)
static mut FULL: Option<HashMap<&'static str, (String, f32)>> = None;
/// One of its quests is still to be filled by this on such ones.
unsafe fn hungers(tag: u32, with: &str, whom: &str) -> bool {
    QUESTS.iter().filter(|q| q.1 == whom && q.2.contains(&with)).any(|q| {
        if !has(tag, q.0) { return false }
        let all: &'static mut Option<HashMap<&'static str, (String, f32)>> = &mut *std::ptr::addr_of_mut!(FULL);
        let (token, full) = all.get_or_insert_with(HashMap::new).entry(q.0).or_insert_with(|| (field(BEHAVIORS, q.0, "TokenId"), {
            // done when the last of its steps is; `Max` is often no more than a large number
            let last = (0..6).map(|k| number(&field(BEHAVIORS, q.0, &format!("ConditionalEvents[{k}].CompareValue")))).fold(0.0, f32::max);
            if last > 0.0 { last } else { number(&field(BEHAVIORS, q.0, "Max")) }
        }));
        *full <= 0.0 || (native(TOKENS, &[&(tag as u64) as *const u64 as u64, text(token)]) as i32 as f32 / 4096.0) < *full
    })
}
/// A quest that wants a hero struck, an ability of it ready and one of them only just out of its reach: up to him, when it is no worse there than here.
unsafe fn step_up(me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky) -> Option<Next> {
    let n = numbers(side);
    if me.part < 0.6 || n.quests <= 0.0 || foes.len() > ours.len().max(1) || property(me.tag, 6) > 0.0 && property(me.tag, ENERGY_PART) / 100.0 < n.quests { return None }
    let cell = &(me.tag as u64) as *const u64 as u64;
    for k in 1..=native(ABILITIES_OF, &[cell]) as u64 {
        let ability = string(passing(native(ABILITY_OF, &[cell, k]) as u64) as u32);
        let Some(strike) = strike(&ability).filter(|s| !s.helps && !s.big) else { continue };
        if !hungers(me.tag, &ability, "hero") || native(COOLDOWN, &[cell, text(&field(ABILITIES, &ability, "Cost[0].Cooldown.Link"))]) as i32 > 0 { continue }
        let far = match strike.figure { Figure::Line { long, .. } | Figure::Cone { long, .. } => long - 0.5, Figure::Circle { range, .. } | Figure::Unit { range } => range, Figure::Around { radius } => radius };
        // not hand to hand for one stack, and not below their towers
        let to = foes.iter().filter(|f| { let left = away(f.at, me.at) - far; left > 0.0 && left < n.steps_up && (far > f.reach + 1.0 || me.reach < LONG) })
            .min_by(|a, b| away(a.at, me.at).total_cmp(&away(b.at, me.at))).map(|f| f.at);
        let Some(to) = to.filter(|t| !sky.towers.iter().any(|w| w.0 != side && away(w.1, *t) < w.2 + far)) else { continue };
        return Some(Next::Go(to))
    }
    None
}
/// How far the quests of the heroes are, for the trials: PLAY_STACKS=1, once a minute.
pub(super) unsafe fn stacks() {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if super::super::LOOP % 960 != 0 || !*ON.get_or_init(|| std::env::var_os("PLAY_STACKS").is_some()) { return }
    for p in 1..=10u8 {
        let Some(tag) = fighter(p) else { continue };
        let mut told: Vec<&str> = Vec::new();
        for q in QUESTS.iter() { if has(tag, q.0) && !told.contains(&q.0) {
            told.push(q.0);
            eprintln!("STACKS {} {p} {} {:.0}", super::super::LOOP, q.0, native(TOKENS, &[&(tag as u64) as *const u64 as u64, text(&field(BEHAVIORS, q.0, "TokenId"))]) as i32 as f32 / 4096.0)
        } }
    }
}
/// After how many seconds an ability strikes so far away: the cast, the delays and the flight.
fn arrives(ability: &str, far: f32) -> Option<f32> {
    static ALL: std::sync::LazyLock<HashMap<&'static str, [f32; 4]>> = std::sync::LazyLock::new(|| include_str!("arrives.tsv").lines().map(|l| { let mut c = l.split('\t'); (c.next().unwrap(), std::array::from_fn(|_| number(c.next().unwrap_or("")))) }).collect());
    let [wait, speed, faster, most] = *ALL.get(ability)?;
    if most <= 0.0 { return Some(wait) }
    let speed = speed.min(most);
    // it gathers speed until it has its greatest, and keeps that
    let until = if faster > 0.0 { (most - speed) / faster } else { 0.0 };
    let gathered = speed * until + faster * until * until / 2.0;
    Some(wait + if far <= gathered { ((speed * speed + 2.0 * faster * far).sqrt() - speed) / faster } else if faster > 0.0 { until + (far - gathered) / most } else { far / speed.max(0.01) })
}
/// A wave is struck with what a quest of his counts on it.
unsafe fn feed(u: u64, me: &Body, side: bool, sky: &Sky) -> Option<Next> {
    if !QUESTS.iter().any(|q| q.1 == "minion" && has(me.tag, q.0)) || property(me.tag, 6) > 0.0 && property(me.tag, ENERGY_PART) / 100.0 < numbers(side).feeds { return None }
    let creeps: Vec<Body> = sky.creeps.iter().filter(|c| c.red != side && away(c.at, me.at) < 14.0).map(|c| Body { tag: c.tag, at: c.at, radius: c.radius, part: 1.0, life: c.life, reach: c.reach, heals: false }).collect();
    if creeps.is_empty() { None } else { cast_at(u, me, &creeps, &[], side, sky, At::Feeding) }
}
/// What lies about and is worth a few steps: experience no one of ours stands near to, and what heals for who needs it or counts it.
unsafe fn fetch(player: u8, me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky) -> Option<Next> {
    let far = numbers(side).fetches;
    if far <= 0.0 || sky.globes.is_empty() && sky.regen.is_empty() && sky.loot.is_empty() { return None }
    let safe = |at: [f32; 2]| foes.iter().all(|f| away(f.at, at) > f.reach.max(LONG) + 2.0) && !sky.towers.iter().any(|t| t.0 != side && away(t.1, at) < t.2 + 1.5)
        && captain::can_advance(player, me, at, ours);
    let mine = |at: [f32; 2]| ours.iter().all(|o| o.tag == me.tag || away(o.at, at) >= away(me.at, at));
    let experience = sky.globes.iter().filter(|g| g.0 == side && away(g.1, me.at) > DRAWS - 0.7 && mine(g.1)).map(|g| (away(g.1, me.at) - DRAWS, g.1));
    let wants = me.part < 0.85 || property(me.tag, 6) > 0.0 && property(me.tag, ENERGY_PART) < 70.0 || numbers(side).quests > 0.0 && hungers(me.tag, "-", "globe");
    let heals = sky.regen.iter().filter(|g| wants && g.0.is_none_or(|s| s == side) && mine(g.1)).map(|g| (away(g.1, me.at), g.1));
    let loot = sky.loot.iter().filter(|g| if g.1 { me.part < 0.85 && red(g.0) == Some(side) && mine(g.2) } else { g.0 == player }).map(|g| (away(g.2, me.at), g.2));
    experience.chain(heals).chain(loot).filter(|g| g.0 < far && safe(g.1)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|g| Next::Go(g.1))
}
/// The talents: each as soon as its level is there, before the game's AI looks (every half second). A tier in which it has one already, from a
/// scenario or a person, is left alone; and one the hero of this build does not have is the game's own choice.
static BUILDS: std::sync::LazyLock<HashMap<&str, Vec<&str>>> = std::sync::LazyLock::new(|| include_str!("builds.tsv").lines().filter_map(|l| { let mut w = l.split('\t'); Some((w.next()?, w.collect())) }).collect());
unsafe fn learn(player: u8) {
    if red(player).is_none_or(|side| numbers(side).builds <= 0.0) || waits_for_talents(player) { return }
    let Some(tag) = fighter(player) else { return };
    given_back(|| {
        let unit = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
        let hero = unit.strip_prefix("Hero").unwrap_or(&unit);
        let Some(build) = BUILDS.get(hero) else { return };
        let level = captain::level(tag);
        static mut TREES: Option<HashMap<String, Vec<(String, u64, u64)>>> = None;
        let trees: &'static mut Option<HashMap<String, Vec<(String, u64, u64)>>> = &mut *std::ptr::addr_of_mut!(TREES);
        let tree = trees.get_or_insert_with(HashMap::new).entry(hero.to_owned()).or_insert_with(|| tree(hero));
        for (k, from) in [1, 4, 7, 10, 13, 16, 20].into_iter().enumerate() {
            if level < from { break }
            let tier = k as u64 + 1;
            if tree.iter().any(|t| t.1 == tier && native(HAS_TALENT, &[player as u64, text(&t.0)]) as u8 != 0) { continue }
            let Some(t) = tree.iter().find(|t| t.1 == tier && build.get(k) == Some(&t.0.as_str())) else { continue };
            if let Err(e) = script("libGame_gf_TalentsChooseTalentForPlayer", &[tier, t.2, player as u64]) { eprintln!("TALENT {player} {}: {e}", t.0) }
            else if captain::says() { eprintln!("TALENT {} {player} {hero} {}", super::super::LOOP, t.0) }
        }
    })
}
unsafe fn cast_at(u: u64, me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky, at: At) -> Option<Next> {
    let (creeps, passing_by) = (matches!(at, At::Creeps | At::Feeding), at == At::Passing);
    if numbers(side).casts <= 0.0 || foes.is_empty() { return None }
    let cell = &(me.tag as u64) as *const u64 as u64;
    let real = |x: u32| x as i32 as f32 / 4096.0;
    let poor = property(me.tag, 6) > 0.0 && property(me.tag, ENERGY_PART) / 100.0 < numbers(side).reserve;
    let together = numbers(side).together > 0.0 && !creeps;
    let going: Vec<[f32; 2]> = foes.iter().map(|f| {
        let way = passing(native(VELOCITY, &[&(f.tag as u64) as *const u64 as u64]) as u64);
        [POINT_X, POINT_Y].map(|n| real(native(n, &[way])))
    }).collect();
    let mut all: Vec<(bool, String, Strike)> = Vec::new();
    for k in 1..=native(ABILITIES_OF, &[cell]) as u64 {
        let ability = string(passing(native(ABILITY_OF, &[cell, k]) as u64) as u32);
        if let Some(strike) = strike(&ability) { all.push((numbers(side).quests > 0.0 && hungers(me.tag, &ability, if creeps { "minion" } else { "hero" }), ability, strike)) }
    }
    // what is to come first in a fight, as those who play him write it down (plans.tsv); what they do not name comes after it
    let rank = |ability: &str| if at == At::Fight && numbers(side).combos > 0.0 { plan(me.tag).map_or(0, |p| p.order.iter().position(|a| *a == ability).unwrap_or(99)) } else { 0 };
    let profile = if at == At::Fight { kit(me.tag, side) } else { None };
    let danger = profile.is_some_and(|k| me.part < k.caution || foes.iter().any(|f| {
        f.reach < LONG && ours.iter().any(|o| (o.heals || o.reach >= LONG) && gap(o, f) < 2.5)
    }));
    let controlled = profile.is_some() && foes.iter().any(|f| gap(me,f) <= 9.0 && held(f.tag) > 0.2);
    let rescue = me.heals && profile.is_some() && ours.iter().any(|o| o.part < 0.38 && gap(me,o) <= 8.0);
    all.sort_by_cached_key(|a| (rescue && !a.2.helps,
        profile.map_or(0, |k| k.rank(&a.1, danger, controlled)), !a.0, rank(&a.1)));
    let mana = if property(me.tag, 6) > 0.0 { property(me.tag, ENERGY_PART) / 100.0 } else { 1.0 };
    for (hungry, ability, strike) in all {
        if at == At::Feeding && !hungry { continue }
        // whoever only comes by: not with what decides a fight, and not with the last mana
        if passing_by && (strike.helps || strike.big || strike.holds > 0.0 && !hungry || mana < if hungry { numbers(side).quests } else { numbers(side).pokes }) { continue }
        if strike.helps {
            // a healer does not wait with it until it is nearly too late
            let Figure::Unit { range } = strike.figure else { continue };
            let from = if strike.big { numbers(side).heals_below * 0.5 } else { profile.filter(|k| k.heal > 0.0).map_or(numbers(side).heals_below, |k| k.heal) };
            if !me.heals || from <= 0.0 { continue }
            let Some(hurt) = ours.iter().filter(|o| gap(me, o) <= range && o.part < from).min_by(|a, b| a.part.total_cmp(&b.part)) else { continue };
            let command = passing(native(ABILITY, &[text(&ability), 0]) as u64);
            if command == 0 { continue }
            let order = native(ORDER_UNIT, &[command, &(hurt.tag as u64) as *const u64 as u64]) as u64;
            passing(order);
            if thing(order) == 0 || verdict(u, order) != 0 { continue }
            return Some(Next::Cast(ability, Target::Unit(hurt.tag)))
        }
        // where they will be when it comes
        let there_soon: Vec<[f32; 2]> = foes.iter().zip(&going).map(|(f, go)| {
            let soon = if numbers(side).aims > 0.0 { arrives(&ability, away(me.at, f.at)).map(|t| t / (1.0 + t / numbers(side).aims)) } else { None }.unwrap_or(numbers(side).lead);
            [f.at[0] + go[0] * soon, f.at[1] + go[1] * soon]
        }).collect();
        let hits = |to: [f32; 2], j: usize| -> bool {
            let (at, r) = (there_soon[j], foes[j].radius);
            let turn = |a: [f32; 2], b: [f32; 2]| { let d = (angle(a[1], a[0]) - angle(b[1], b[0])).abs(); d.min(std::f32::consts::TAU - d) };
            let (way, off) = ([to[0] - me.at[0], to[1] - me.at[1]], [at[0] - me.at[0], at[1] - me.at[1]]);
            let far = long(off[0], off[1]);
            match strike.figure {
                Figure::Circle { radius, .. } => away(at, to) < radius + r * 0.5,
                Figure::Cone { long, arc } => far < long && turn(way, off) < arc / 2.0,
                Figure::Line { long, wide } => { let n = away(way, [0.0, 0.0]).max(0.01); let along = (off[0] * way[0] + off[1] * way[1]) / n; along > 0.0 && along < long && (off[0] * way[1] - off[1] * way[0]).abs() / n < wide / 2.0 + r * 0.5 }
                Figure::Unit { .. } => at == to || strike.jumps > 0.0 && away(at, to) < strike.jumps,
                Figure::Around { radius } => far < radius,
            }
        };
        let in_range = |j: usize| { let far = away(me.at, there_soon[j]); match strike.figure {
            Figure::Circle { range, .. } => far <= range, Figure::Cone { long, .. } => far <= long - 0.5, Figure::Line { long, .. } => far <= long - 0.5,
            Figure::Unit { range } => gap(me, &foes[j]) <= range, Figure::Around { radius } => far <= radius } };
        // the first one on the way takes it
        let free = |j: usize| { let Figure::Line { wide, .. } = strike.figure else { return true }; if !strike.first { return true }
            let (to, far) = (there_soon[j], away(me.at, there_soon[j]).max(0.01));
            let way = [(to[0] - me.at[0]) / far, (to[1] - me.at[1]) / far];
            creeps || !sky.creeps.iter().any(|c| { let off = [c.at[0] - me.at[0], c.at[1] - me.at[1]]; let along = off[0] * way[0] + off[1] * way[1]; c.red != side && along > 0.0 && along < far && (off[0] * way[1] - off[1] * way[0]).abs() < wide / 2.0 + c.radius }) };
        let focus = if !creeps { captain::target(me.tag, side) } else { 0 };
        let kept_for: Vec<f32> = if strike.holds > 0.0 && !creeps { let n = numbers(side); foes.iter().map(|f| book::hold_worth(me, f, ours, &n)).collect() } else { Vec::new() };
        let best = (0..foes.len()).filter(|j| in_range(*j) && free(*j)).map(|j| {
            let hit: Vec<usize> = (0..foes.len()).filter(|i| hits(there_soon[j], *i)).collect();
            // one who is held cannot step out of it: what strikes goes there first; what holds goes to those who are still free
            let worth = |i: usize| 1.0 + (1.0 - foes[i].part) + if together && held(foes[i].tag) > 0.2 { if strike.holds > 0.0 { -1.0 } else { 1.0 } } else { 0.0 }
                + if strike.holds > 0.0 && !creeps { kept_for[i] } else { 0.0 };
            let bonus = if focus != 0 && hit.iter().any(|i| foes[*i].tag == focus && (strike.holds <= 0.0 || held(focus) <= 0.2)) { numbers(side).volley } else { 0.0 };
            (hit.iter().map(|i| worth(*i)).sum::<f32>() + bonus, hit.len(), hit.iter().map(|i| foes[*i].part).fold(1.0, f32::min), j)
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, many, least, j)) = best else { continue };
        let on = |j: usize| (0..foes.len()).filter(|i| hits(there_soon[j], *i)).collect::<Vec<_>>();
        let sure = together && held(foes[j].tag) > 0.2;
        // whoever is free walks out of what comes late: that is kept for one who is held
        if numbers(side).sure > 0.0 && !creeps && many < 2 && !sure {
            let out = match strike.figure { Figure::Circle { radius, .. } => radius, Figure::Line { wide, .. } => wide / 2.0, _ => f32::MAX } + foes[j].radius * 0.5;
            if arrives(&ability, away(me.at, foes[j].at)).is_some_and(|t| property(foes[j].tag, SPEED) * t * numbers(side).sure > out) { continue }
        }
        // a second stun on top of the first one is wasted, unless it goes on where the other ends
        if together && strike.holds > 0.0 && on(j).iter().all(|i| held(foes[*i].tag) > 0.4) { continue }
        if creeps && (strike.big || (many as f32) < numbers(side).minions && foes[j].life < 3000.0 && !hungry) { continue }
        if numbers(side).saves > 0.0 && strike.big && many < 2 && least > 0.5 && !sure || poor && least > 0.4 && many < 3 { continue }
        let to = match strike.figure { Figure::Unit { .. } => Target::Unit(foes[j].tag), Figure::Around { .. } => Target::None, _ => Target::Point(there_soon[j]) };
        let command = passing(native(ABILITY, &[text(&ability), 0]) as u64);
        if command == 0 { continue }
        let order = match &to { Target::Point(at) => native(ORDER_POINT, &[command, point(*at)]), Target::Unit(tag) => native(ORDER_UNIT, &[command, &(*tag as u64) as *const u64 as u64]), _ => native(ORDER, &[command]) } as u64;
        passing(order);
        if thing(order) == 0 || verdict(u, order) != 0 { continue }
        if together && strike.holds > 0.0 {
            let now = super::super::LOOP;
            let sent: &mut Vec<(u32, u32)> = &mut *std::ptr::addr_of_mut!(PROMISED);
            sent.retain(|p| p.1 > now);
            sent.extend(on(j).iter().map(|i| (foes[*i].tag, now + ON_ITS_WAY)));
        }
        if measures() && !creeps && matches!(to, Target::Point(_)) {
            if let Some(t) = arrives(&ability, away(me.at, foes[j].at)) {
                let out = match strike.figure { Figure::Circle { radius, .. } => radius, Figure::Line { wide, .. } => wide / 2.0, _ => 0.0 } + foes[j].radius * 0.5;
                (*std::ptr::addr_of_mut!(SENT)).push(Sent { when: super::super::LOOP + (t * A_SECOND).round() as u32, ability: ability.clone(), whom: foes[j].tag, from: me.at, at: foes[j].at, go: going[j], out, t, line: matches!(strike.figure, Figure::Line { .. }) });
            }
        }
        return Some(Next::Cast(ability, to))
    }
    None
}
/// What was sent off at a place and has not struck yet: PLAY_AIMS=1 tells how far from whom it was meant for it came down, for every share of the lead.
struct Sent { when: u32, ability: String, whom: u32, from: [f32; 2], at: [f32; 2], go: [f32; 2], out: f32, t: f32, line: bool }
static mut SENT: Vec<Sent> = Vec::new();
fn measures() -> bool { static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("PLAY_AIMS").is_some()); *ON }
unsafe fn came() {
    let all: &mut Vec<Sent> = &mut *std::ptr::addr_of_mut!(SENT);
    let now = super::super::LOOP;
    all.retain(|s| s.when + 64 > now && s.when < now + 640);
    for s in all.iter().filter(|s| s.when == now) {
        if there(s.whom).is_err() { continue }
        let is = body(s.whom).at;
        let off = |k: f32| {
            let to = [s.at[0] + s.go[0] * s.t * k, s.at[1] + s.go[1] * s.t * k];
            if !s.line { return away(to, is) }
            let (way, o) = ([to[0] - s.from[0], to[1] - s.from[1]], [is[0] - s.from[0], is[1] - s.from[1]]);
            (o[0] * way[1] - o[1] * way[0]).abs() / away(way, [0.0; 2]).max(0.01)
        };
        eprintln!("AIM {} {:.2} {:.2} {:.2} {}", s.ability, s.t, s.out, away(s.go, [0.0; 2]), (0..=5).map(|k| format!("{:.2}", off(k as f32 / 5.0))).collect::<Vec<_>>().join(" "));
    }
}
/// So long, in loops, the others count on a stun one of them has just sent off: the cast and the flight; then it is there or has missed.
const ON_ITS_WAY: u32 = 12;
/// It is a fight: one of them can reach us or we him in a moment, or several of both sides stand together. Until then the tree leads: lanes, camps, the goals.
fn engaged(me: &Body, foes: &[Body], ours: &[Body], more: f32) -> bool {
    more == 0.0 || foes.iter().any(|f| gap(me, f) < me.reach.max(f.reach) + more) || ours.len() >= 3 && foes.len() >= 3
}
/// A fight of many: whom they all shoot at, a shot as soon as the next one is due, and in the time between the place that is best for one's part in it.
unsafe fn fight(me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky, ground: Option<&Ground>, speed: f32) -> Option<Next> {
    let n = numbers(side);
    let cell = &(me.tag as u64) as *const u64 as u64;
    let real = |x: u32| x as i32 as f32 / 4096.0;
    if native(WEAPONS, &[cell]) == 0 || foes.is_empty() { return None }
    let under = |at: [f32; 2]| sky.towers.iter().any(|t| t.0 != side && away(t.1, at) < t.2 + 1.5);
    let mates: Vec<&Body> = ours.iter().filter(|o| o.tag != me.tag).collect();
    let aims: Vec<u32> = mates.iter().map(|o| target_of(o.tag)).collect();
    let will = will::wants(me.tag);
    let profile = kit(me.tag, side);
    let weary = will == Will::Hold || will != Will::In && me.part < profile.map_or(n.weary, |k| k.caution);
    let many = mates.len() as f32;
    let middle = (many > 0.0).then(|| mates.iter().fold([0.0f32; 2], |c, o| [c[0] + o.at[0] / many, c[1] + o.at[1] / many]));
    let front = me.reach < LONG && !me.heals;
    let soft: Vec<&&Body> = mates.iter().filter(|o| o.reach >= LONG || o.heals).collect();
    // one of theirs that is at our shooters, for those who stand in front of them
    let bothers = |f: &Body| front && soft.iter().any(|o| gap(o, f) < f.reach + 1.5);
    // whom they bring down the soonest: little life left, near, alone, and others are at it already
    let worth = |f: &&Body| f.life * (1.0 + n.alone * foes.iter().filter(|o| o.tag != f.tag && away(o.at, f.at) < 7.0).count() as f32) / if bothers(f) { 1.0 + n.peel } else { 1.0 } * (1.0 + n.nearer * (gap(me, f) - me.reach).max(0.0)) * if f.heals { n.healer } else { 1.0 } * if n.spent > 0.0 && gone(f.tag) { 1.0 - n.spent } else { 1.0 } / (1.0 + n.focus * aims.iter().filter(|a| **a == f.tag).count() as f32);
    let focus = captain::target(me.tag, side);
    let priority = |f: &&Body| {
        let bonus = profile.map_or(0.0, |k| {
            let close = foes.iter().filter(|o| o.tag != f.tag && gap(o, f) < 4.0).count();
            let diver = f.reach < LONG && soft.iter().any(|o| gap(o, f) < 2.5);
            let d = gap(me, f);
            k.bonus(f.part, d, d <= me.reach + 0.25, diver, close == 0, close >= 1, held(f.tag) > 0.2)
        });
        worth(f) / (1.0 + bonus + if f.tag == focus { n.volley } else { 0.0 })
    };
    let target = foes.iter().filter(|f| (!under(f.at) || f.part < 0.15) && (n.chase == 0.0 || gap(me, f) <= me.reach + 0.5 || middle.is_none_or(|c| away(c, f.at) < n.chase))).min_by(|a, b| priority(a).total_cmp(&priority(b)).then(a.tag.cmp(&b.tag)))?;
    let (period, left) = (period(cell), left(cell));
    let weapon = string(passing(native(WEAPON_IS, &[cell, 1]) as u64) as u32);
    let swings = number(&field(WEAPONS_OF, &weapon, "DamagePoint"));
    let long = me.reach >= LONG;
    let slack = if long || weary { 0.3 } else { 1.5 };
    if left <= 2.0 / A_SECOND || left > 0.0 && period - left < swings + 1.0 / A_SECOND {
        // someone else is in reach while the one it wants is not
        let now = if gap(me, target) <= me.reach + slack { Some(target) } else { foes.iter().filter(|f| gap(me, f) <= me.reach + 0.1).min_by(|a, b| a.life.total_cmp(&b.life)) };
        if let Some(now) = now { return Some(Next::Shoot(now.tag)) }
    }
    let needy = mates.iter().min_by(|a, b| a.part.total_cmp(&b.part)).filter(|_| me.heals);
    let stand = if n.stands > 0.0 && captain::is_tank(me.tag) { book::front_stand(&soft, foes) } else { None };
    let good = |at: [f32; 2]| {
        let mut good = 0.0f32;
        if let Some(s) = stand { good -= (away(at, s) - 1.5).max(0.0) * n.stands }
        if n.apart > 0.0 && front { for o in mates.iter().filter(|o| o.reach < LONG && !o.heals) { good -= (3.0 - away(at, o.at)).max(0.0) * n.apart } }
        let far = |b: &Body| away(at, b.at) - b.radius - me.radius;
        match needy {
            Some(o) => good -= (away(at, o.at) - n.heals_from).max(0.0),
            None => good -= (far(target) - (me.reach - if long { 0.5 } else { 0.0 }).max(0.3)).max(0.0) * if weary { 0.3 } else { 1.0 },
        }
        let fear = n.fear * profile.map_or(1.0, |k| k.spacing()) * if weary { 2.0 } else if me.heals { 1.5 } else if long { 1.0 } else { n.melee_fear };
        for f in foes { good -= (f.reach + if f.reach < LONG { n.arm } else { 0.0 } - far(f)).max(0.0) * fear * f.part.max(0.3) }
        if let Some(c) = middle { good -= (away(at, c) - n.spread).max(0.0) * n.mates }
        // behind those of ours who take the blows
        if !front {
            let first = |at: [f32; 2]| foes.iter().map(|f| away(at, f.at)).fold(f32::MAX, f32::min);
            if let Some(line) = mates.iter().filter(|o| o.reach < LONG && !o.heals).map(|o| first(o.at)).min_by(|a, b| a.total_cmp(b)) { good -= (line + 2.0 - first(at)).max(0.0) * if me.heals && n.keeps_back > 0.0 { n.keeps_back } else { n.behind } }
        }
        if ground.is_some_and(|g| g.burns(at)) { good -= 10.0 }
        if under(at) { good -= 6.0 }
        good
    };
    let step = (speed * n.step).max(1.0);
    let mut best = (good(me.at) + 0.1, None);
    for way in ways() {
        let at = [me.at[0] + way[0] * step, me.at[1] + way[1] * step];
        let value = good(at);
        if value > best.0 && native(PASSABLE, &[point(at)]) as u8 != 0 && is_free(me.at, way, 1.0) { best = (value, Some([me.at[0] + way[0] * 2.5, me.at[1] + way[1] * 2.5])) }
    }
    Some(best.1.map_or(Next::Wait, Next::Go))
}
/// After the nearest one it is set on, wherever that is; not under the towers, there the tree has its say.
unsafe fn hunt(me: &Body, prey: &[u8], side: bool, sky: &Sky) -> Option<Next> {
    let far = prey.iter().filter(|p| red(**p) == Some(!side)).filter_map(|p| {
        let tag = fighter(*p)?;
        let u = there(tag).ok()?;
        (in_play(u) && native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 != 0).then(|| place_of(tag))
    }).min_by(|a, b| away(*a, me.at).total_cmp(&away(*b, me.at)))?;
    let left = away(far, me.at);
    if left < 16.0 && sky.towers.iter().any(|t| t.0 != side && away(t.1, far) < t.2 + 1.5) || left < 2.0 { return None }
    if left > RIDES && !has(me.tag, "Mounted") && super::super::LOOP % 32 == 0 { return Some(Next::Use("Mount")) }
    Some(Next::Go(far))
}
/// Straight away from it, or as nearly so as there is room to.
unsafe fn back(me: &Body, from: &Body) -> Option<[f32; 2]> {
    let turn = angle(me.at[1] - from.at[1], me.at[0] - from.at[0]);
    [0.0f32, 0.5, -0.5, 1.0, -1.0, 1.4, -1.4].iter().map(|x| way_of(turn + x)).find(|way| is_free(me.at, *way, 2.0)).map(|way| [me.at[0] + way[0] * 2.5, me.at[1] + way[1] * 2.5])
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
