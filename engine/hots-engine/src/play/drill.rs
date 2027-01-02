//! Habits: what a hero of a training does over and over, told in one line (`Command::Behave`). He walks at random in a place, goes a route, keeps
//! a distance, steps out of missiles as well and as quickly as he is told to, and tries one and the same combo again and again, so that somebody can
//! practise against it. Neither the game's tree nor our own rules (hands.rs) lead him meanwhile.
//!
//! The line is parts between `;`:
//!   stand | wander X Y R | box X Y W H | route loop|back|once X,Y X,Y... | keep P NEAR FAR | chase P | flee P | strafe P
//!   guard P Q FAR (stands so far from P toward Q: what Q throws at P hits him first)
//!   leash X Y R | dodge SHARE REACT | attack P (0: the nearest) | fresh 0|1 (cooldowns and mana as new before a combo; 1 if nothing is said)
//!   cast P EVERY AIM RANGE STEP...    P 0: the nearest; EVERY in seconds; AIM in percent; RANGE in cells
//! A step: Ability1 [@self|@unit|@between|@other|@again] [>away] (the last: what is thrown in a direction goes away from him, not to him). @between: between
//! him and the prey; @other: at another enemy hero near the prey, else at what he has put there himself, and without either the step is left out; @again:
//! where the @other before it has drawn the prey, else at the prey. wait0.5, held (goes on once the prey
//! is held), hit (once the step before has struck). held and hit give the combo up after `PATIENCE`.
//!
//! A button is pressed only where it does what it is there for (`suits`): what strikes, no further away than it reaches; what heals him, once he lacks as
//! much as it gives; what else he does to himself, in a fight. A combo waits for that with its first step; of the others, one that does not suit is left out.
//!
//! What the data make him draw before he lets it go (TargetingEnterEffect: Hanzo's bow) he draws, walking, until it reaches whom it is meant for.
//!
//! What is by chance comes from the loop and the player alone, and all it remembers goes back with the match (`keep`, `put_back`).
use super::*;

const PATIENCE: u32 = 28;
/// An ability that cannot be cast yet is tried for so long.
const TRIED: u32 = 20;
/// An order to walk is said again no more often than this.
const SAID: u32 = 3;
/// So far from the prey is the other one looked for, and so far from the prey is put what comes between.
const NEAR: f32 = 12.0;
const BESIDE: f32 = 4.0;

#[derive(Clone, Debug, PartialEq)]
enum Moves { Stand, Wander([f32; 3]), Box([f32; 4]), Route { turn: char, points: Vec<[f32; 2]> }, Keep { of: u8, near: f32, far: f32 }, Chase(u8), Flee(u8), Strafe(u8), Guard { whom: u8, from: u8, far: f32 } }
#[derive(Clone, Debug, PartialEq)]
enum Move { Press { slot: String, at: char, away: bool }, Wait(f32), Held, Hit }
#[derive(Clone, Debug, PartialEq)]
struct Combo { of: u8, every: f32, aim: f32, range: f32, steps: Vec<Move> }
#[derive(Clone, Debug, PartialEq)]
struct Habit { moves: Moves, leash: Option<[f32; 3]>, dodge: Option<(f32, u32)>, attack: Option<u8>, fresh: bool, combos: Vec<Combo> }
/// How far he is with it.
#[derive(Clone, Debug, Default)]
struct State {
    /// Where he goes, since when, and which point of the route it is; which way along it.
    to: Option<[f32; 2]>, since: u32, point: usize, back: bool, said: (u32, [f32; 2]),
    /// The danger he has seen, since when it has not been seen any more, and whether he heeds it.
    saw: Option<(u32, u32, bool)>,
    /// By combo: when the next one begins. The one that goes on: which, its step, since when, whether the step's order was given.
    next: Vec<u32>, on: Option<(usize, usize, u32, bool)>,
    /// What was cast and has not struck yet: since when, until when, whom, the slot; and whether the last one has struck.
    out: Vec<(u32, u32, u32, String)>, struck: Option<bool>,
    /// Where the prey is drawn by what was thrown at another.
    drawn: Option<[f32; 2]>,
    /// The ability he draws now.
    bow: Option<String>,
}
/// What became of a button.
#[derive(Clone, Copy, PartialEq)]
enum Pressed { Given, Draws, No }
/// An ability that is drawn before it is let go. The game's own client runs the enter effect as soon as one aims with it and the exit effect when one
/// does not any more; for the AI there are buttons with the same effects (HanzoStormBowAIPrecast, HanzoStormBowAICancel).
#[derive(Clone)]
struct Bow {
    begins: Button, ends: Button,
    /// The behaviors that lie on who draws: those without an end of their own as long as he does (a stun takes them off), the others until it is drawn whole.
    keeps: Vec<String>, grows: Vec<String>,
    /// The missile's effect: how far it goes by now stands in this player's catalog (HanzoStormBowResetMinimumRange begins it, the hero's script lengthens it).
    launch: Option<String>,
}
#[derive(Clone)]
enum Button { Ability(String), Effect(String) }
static mut BOWS: Option<HashMap<String, Option<Bow>>> = None;
const RUN_EFFECT: u32 = 0x204dfc0; // &unit, effect, &target, catalog, entry (UnitCreateEffectUnitWithSource)
/// Longer than this nobody draws.
const DRAWS: u32 = 64;
unsafe fn bow_of(tag: u32, ability: &str) -> Option<&'static Bow> {
    let all: &'static mut Option<HashMap<String, Option<Bow>>> = &mut *std::ptr::addr_of_mut!(BOWS);
    all.get_or_insert_with(HashMap::new).entry(ability.to_owned()).or_insert_with(|| given_back(|| {
        let of = |name: &str| field(ABILITIES, ability, name);
        let (enter, exit) = (of("TargetingEnterEffect"), of("TargetingExitEffect"));
        if enter.is_empty() { return None }
        let cell = &(tag as u64) as *const u64 as u64;
        let own: Vec<String> = (1..=native(ABILITIES_OF, &[cell]) as u64).map(|k| string(passing(native(ABILITY_OF, &[cell, k]) as u64) as u32)).collect();
        let button = |effect: String| own.iter().find(|a| class(ABILITIES, a) == INSTANT && field(ABILITIES, a, "Effect[0]") == effect).map_or(Button::Effect(effect.clone()), |a| Button::Ability(a.clone()));
        let (mut keeps, mut grows, mut launch) = (Vec::new(), Vec::new(), None);
        each_of(&enter, 5, &mut |effect| {
            let behavior = field(EFFECTS, effect, "Behavior");
            if behavior.is_empty() { return }
            if number(&field(BEHAVIORS, &behavior, "Duration")) > 0.0 { grows.push(behavior) } else { keeps.push(behavior) }
        });
        each_of(&of("Effect[0]"), 5, &mut |effect| if launch.is_none() && !field(EFFECTS, effect, "AmmoUnit").is_empty() { launch = Some(effect.to_owned()) });
        Some(Bow { begins: button(enter), ends: button(exit), keeps, grows, launch })
    })).as_ref()
}
/// An effect and all it leads to at once.
unsafe fn each_of(effect: &str, deep: u8, does: &mut dyn FnMut(&str)) {
    if effect.is_empty() { return }
    does(effect);
    if deep == 0 { return }
    let mut next: Vec<String> = (0..24).map(|k| field(EFFECTS, effect, &format!("EffectArray[{k}]"))).take_while(|e| !e.is_empty()).collect();
    next.push(field(EFFECTS, effect, "CaseDefault"));
    for one in next { each_of(&one, deep - 1, does) }
}
/// The share of his life this gives back to who casts it, if it is there for that: at once, or by a behavior it puts on him.
unsafe fn mends(effect: &str) -> Option<f32> {
    let (mut all, mut is) = (0.0, false);
    let healer = |effect: &str| { let of = |name: &str| field(EFFECTS, effect, name); (!effect.is_empty() && of("ImpactUnit.Value") == "Caster" && of("ValidatorArray[0]").is_empty()).then(|| of("RechargeVitalFraction")).filter(|share| !share.is_empty()) };
    each_of(effect, 5, &mut |effect| {
        let (behavior, one) = (field(EFFECTS, effect, "Behavior"), healer(effect));
        if let Some(share) = one { (all, is) = (all + number(&share), true) }
        if behavior.is_empty() || field(EFFECTS, effect, "WhichUnit.Value") != "Caster" { return }
        let of = |name: &str| field(BEHAVIORS, &behavior, name);
        if let Some(share) = healer(&of("PeriodicEffect")) { (all, is) = (all + number(&share) * (number(&of("Duration")) / number(&of("Period")).max(1.0 / A_SECOND)).floor(), true) }
    });
    is.then_some(all)
}
/// Whether it would do now what it is there for.
unsafe fn suits(me: &Body, prey: &Body, ability: &str) -> bool {
    let far = away(me.at, prey.at);
    match strike(ability).map(|s| s.figure) {
        Some(Figure::Around { radius }) => far < radius,
        Some(Figure::Unit { range }) => gap(me, prey) <= range,
        Some(Figure::Circle { range, .. }) => far <= range,
        Some(Figure::Cone { long, .. }) => far < long,
        // what is drawn first reaches the further the longer it is drawn
        Some(Figure::Line { long, .. }) => far < long || bow_of(me.tag, ability).is_some(),
        None if class(ABILITIES, ability) != INSTANT => { let long = flies(&field(ABILITIES, ability, "Effect[0]"), 5); long <= 0.0 || far < long || bow_of(me.tag, ability).is_some() }
        None => match mends(&field(ABILITIES, ability, "Effect[0]")) { Some(share) => me.part < 1.0 && me.part <= 1.0 - share.min(0.9), None => gap(me, prey) <= me.reach + 0.5 },
    }
}
unsafe fn push(tag: u32, button: &Button) {
    let cell = &(tag as u64) as *const u64 as u64;
    match button {
        Button::Ability(name) => give(tag, name, Target::None),
        Button::Effect(name) if name.is_empty() => {}
        Button::Effect(name) => { native(RUN_EFFECT, &[cell, text(name), cell, EFFECTS, text(name)]); }
    }
}
unsafe fn lies_on(tag: u32, behavior: &str) -> bool { native(BEHAVIOR_IS, &[&(tag as u64) as *const u64 as u64, text(behavior)]) as u8 != 0 }
#[derive(Clone)]
pub struct Led { player: u8, habit: Habit, state: State }
static mut LED: Vec<Led> = Vec::new();
/// The blows and heals between heroes are told to the client (`behave 0 watch`), and those of the last seconds.
static mut TOLD: bool = false;
static mut BLOWS: Vec<Blow> = Vec::new();
/// One hero has done something to another: at which loop, to whom, by which player, with which effect of the data, how much.
#[derive(Clone)]
struct Blow { at: u32, whom: u32, by: u8, effect: String, amount: f32, heals: bool, new: bool, weapon: bool }
/// Who sends the engine's own triggers word of a damage and of a heal; where the parts of the event lie: combat.rs.
const DAMAGE: u32 = 0xadd520; const HEAL: u32 = 0xadd570; const PLAYER_OF: u32 = 0x63d5c0;
static mut SENDERS: [Option<&'static crate::rt::Port>; 2] = [None; 2];
/// The meter of combat.rs listens to the same two: what it takes is given on to here (mod.rs), or no blow would ever count in a training.
pub fn hears(p: &'static crate::rt::Port) -> Option<&'static crate::rt::Port> {
    if !unsafe { live::ON } { return None }
    let (k, run) = match p.rva { DAMAGE => (0, damage as unsafe fn(&[u64]) -> u64), HEAL => (1, heal as unsafe fn(&[u64]) -> u64), _ => return None };
    unsafe { SENDERS[k] = Some(p) }
    Some(Box::leak(Box::new(crate::rt::Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn heard(e: u64, reference: u64, effect: u64, amount: u64, heals: bool) {
    if !TOLD && led().is_empty() { return }
    let by = call(Place::Rva(PLAYER_OF), &[e + reference]) as u8;
    if !(1..=10).contains(&by) { return }
    let link = r64(e + effect);
    let name = if link == 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(r64(link + 8) as *const u8, (r32(link + 0x10) as usize).min(255))).into_owned() };
    let all: &mut Vec<Blow> = &mut *std::ptr::addr_of_mut!(BLOWS);
    all.push(Blow { at: super::super::super::LOOP, whom: r32(e + 0x24), by, effect: name, amount: r32(e + amount) as i32 as f32 / 4096.0, heals, new: true, weapon: false })
}
unsafe fn damage(args: &[u64]) -> u64 { heard(args[0], 0x50, 0x90, 0x34, false); (SENDERS[0].unwrap().run)(args) }
unsafe fn heal(args: &[u64]) -> u64 { if r32(args[0] + 0x50) == 0 { heard(args[0], 0x28, 0x68, 0x58, true) } (SENDERS[1].unwrap().run)(args) }
/// What has come since the loop before: which blows were a weapon's, and all that heroes have done to heroes is told.
unsafe fn blows() {
    let now = super::super::super::LOOP;
    let all: &mut Vec<Blow> = &mut *std::ptr::addr_of_mut!(BLOWS);
    if all.is_empty() { return }
    all.retain(|b| b.at <= now && now - b.at < 64);
    let heroes: Vec<(u32, u8)> = (1..=10u8).filter_map(|p| Some((fighter(p)?, p))).collect();
    all.retain(|b| heroes.iter().any(|h| h.0 == b.whom));
    for blow in all.iter_mut().filter(|b| b.new) {
        blow.new = false;
        if let Some((tag, _)) = heroes.iter().find(|h| h.1 == blow.by).filter(|_| !blow.heals) {
            let cell = &(*tag as u64) as *const u64 as u64;
            blow.weapon = blow.effect.contains("Weapon") || (1..=native(WEAPONS, &[cell]) as u64).any(|k| {
                let weapon = string(passing(native(WEAPON_IS, &[cell, k]) as u64) as u32);
                ["Effect", "DisplayEffect"].iter().any(|n| field(WEAPONS_OF, &weapon, n) == blow.effect)
            });
        }
        if TOLD { live::say(live::Event::Blow { whom: heroes.iter().find(|h| h.0 == blow.whom).map_or(0, |h| h.1), by: blow.by, effect: blow.effect.clone(), amount: blow.amount, heals: blow.heals, weapon: blow.weapon, at: blow.at }) }
    }
}
unsafe fn led() -> &'static mut Vec<Led> { &mut *std::ptr::addr_of_mut!(LED) }

pub type Were = (Vec<Led>, bool, (u32, Vec<(u32, [f32; 2])>));
pub unsafe fn forget() { (LED, TOLD, BLOWS, MISSILES, SEEN, BOWS) = (Vec::new(), false, Vec::new(), None, (0, Vec::new()), None) }
pub unsafe fn keep() -> Were { (led().clone(), TOLD, (*std::ptr::addr_of!(SEEN)).clone()) }
pub unsafe fn put_back(were: Were) { (LED, TOLD, BLOWS, SEEN) = (were.0, were.1, Vec::new(), were.2) }
pub unsafe fn is_led(player: u8) -> bool { led().iter().any(|l| l.player == player) }

/// An empty line: he has no habit any more.
pub unsafe fn behave(player: u8, how: &str) -> Result<(), String> {
    if player == 0 { TOLD = how.trim() == "watch"; return Ok(()) }
    let new = if how.trim().is_empty() { None } else { Some(read(how)?) };
    if let Some(was) = led().iter_mut().find(|l| l.player == player) { was.lets_down() }
    led().retain(|l| l.player != player);
    if let Some(tag) = fighter(player) { set(tag, HANDS, false); give(tag, "stop", Target::None) }
    if let Some(habit) = new {
        // the first combo after half its time, so that nobody is struck at the first loop
        let next = habit.combos.iter().map(|c| super::super::super::LOOP + (c.every * A_SECOND * 0.5) as u32).collect();
        led().push(Led { player, habit, state: State { next, ..State::default() } });
        led().sort_by_key(|l| l.player);
    }
    Ok(())
}
fn read(how: &str) -> Result<Habit, String> {
    let mut habit = Habit { moves: Moves::Stand, leash: None, dodge: None, attack: None, fresh: true, combos: Vec::new() };
    for part in how.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let w: Vec<&str> = part.split_whitespace().collect();
        let wrong = || format!("a habit has no part {part:?}");
        let n = |k: usize| w.get(k).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).ok_or_else(wrong);
        let p = |k: usize| w.get(k).and_then(|x| x.parse::<u8>().ok()).filter(|p| *p <= 10).ok_or_else(wrong);
        match w[0] {
            "stand" => habit.moves = Moves::Stand,
            "wander" => habit.moves = Moves::Wander([n(1)?, n(2)?, n(3)?]),
            "box" => habit.moves = Moves::Box([n(1)?, n(2)?, n(3)?, n(4)?]),
            "route" => {
                let turn = match w.get(1) { Some(&"loop") => 'l', Some(&"back") => 'b', Some(&"once") => 'o', _ => return Err(wrong()) };
                let points = w[2..].iter().map(|at| { let (x, y) = at.split_once(',')?; Some([x.parse().ok()?, y.parse().ok()?]) }).collect::<Option<Vec<[f32; 2]>>>().filter(|all| !all.is_empty()).ok_or_else(wrong)?;
                habit.moves = Moves::Route { turn, points };
            }
            "keep" => habit.moves = Moves::Keep { of: p(1)?, near: n(2)?, far: n(3)? },
            "chase" => habit.moves = Moves::Chase(p(1)?),
            "flee" => habit.moves = Moves::Flee(p(1)?),
            "strafe" => habit.moves = Moves::Strafe(p(1)?),
            "guard" => habit.moves = Moves::Guard { whom: p(1)?, from: p(2)?, far: n(3)? },
            "leash" => habit.leash = Some([n(1)?, n(2)?, n(3)?]),
            "dodge" => habit.dodge = Some((n(1)?, n(2)?.max(0.0) as u32)),
            "attack" => habit.attack = Some(p(1)?),
            "fresh" => habit.fresh = n(1)? != 0.0,
            "cast" => {
                let steps = w.get(5..).unwrap_or_default().iter().map(|s| Some(match *s {
                    "held" => Move::Held,
                    "hit" => Move::Hit,
                    s if s.starts_with("wait") => Move::Wait(s[4..].parse().ok()?),
                    s => {
                        let (s, away) = s.strip_suffix(">away").map_or((s, false), |s| (s, true));
                        let (slot, at) = s.split_once('@').unwrap_or((s, ""));
                        Move::Press { slot: slot.to_owned(), at: match at { "" => 'p', "self" => 's', "unit" => 'u', "between" => 'b', "other" => 'o', "again" => 'a', _ => return None }, away }
                    }
                })).collect::<Option<Vec<_>>>().filter(|s| !s.is_empty()).ok_or_else(wrong)?;
                habit.combos.push(Combo { of: p(1)?, every: n(2)?.max(0.5), aim: n(3)?.clamp(0.0, 100.0), range: n(4)?, steps });
            }
            _ => return Err(wrong()),
        }
    }
    Ok(habit)
}
/// 0 to 1, by the loop, the player and what it is for.
fn chance(player: u8, what: u32) -> f32 {
    let mut h = unsafe { super::super::super::LOOP }.wrapping_mul(0x9e37_79b1) ^ u32::from(player).wrapping_mul(0x85eb_ca77) ^ what.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}
fn tell(player: u8, what: String) { unsafe { live::say(live::Event::Habit { player, what, at: super::super::super::LOOP }) } }

/// The missiles that hit whom they meet: those hands.rs knows by what they carry, and those that are scanned around from the moment they are launched
/// (Stitches' hook, Muradin's bolt, Nova's shot: a launch effect that is, or leads to, a persistent at the missile itself).
static mut MISSILES: Option<HashMap<u16, f32>> = None;
unsafe fn missiles() -> &'static HashMap<u16, f32> {
    let all: &'static mut Option<HashMap<u16, f32>> = &mut *std::ptr::addr_of_mut!(MISSILES);
    all.get_or_insert_with(|| {
        let mut by_name: HashMap<String, f32> = HashMap::new();
        for effect in names(EFFECTS) { given_back(|| {
            let (ammo, launch) = (field(EFFECTS, &effect, "AmmoUnit"), field(EFFECTS, &effect, "LaunchEffect"));
            if ammo.is_empty() || launch.is_empty() { return }
            let reach = scan(&launch, 3);
            if reach > 0.0 { let known = by_name.entry(ammo).or_insert(0.0); *known = known.max(reach) }
        }) }
        let catalog = r64(r64(img(0x3388b18)) + 8 * (UNITS + 1));
        let mut found = shots().clone();
        for l in (0..r32(catalog + 0x90) as u64).map(|k| r64(r64(catalog + 0xa0) + 8 * k)).filter(|l| *l != 0) {
            let name = String::from_utf8_lossy(std::slice::from_raw_parts(r64(l + 8) as *const u8, r32(l + 0x10) as usize)).into_owned();
            if let Some(reach) = by_name.get(&name) { let known = found.entry(r16(l + 0x40)).or_insert(0.0); *known = known.max(*reach) }
        }
        found
    })
}
/// How far around the missile it is looked for somebody, again and again, when it is launched with this effect.
unsafe fn scan(effect: &str, deep: u8) -> f32 {
    let list = |name: &str| (0..6).map(|k| field(EFFECTS, effect, &format!("{name}[{k}]"))).take_while(|e| !e.is_empty()).collect::<Vec<_>>();
    let again = list("PeriodicEffectArray");
    if !again.is_empty() { return if field(EFFECTS, effect, "WhichLocation.Value") == "SourceUnit" { again.iter().map(|e| reach_of(e, 3)).fold(0.0, f32::max) } else { 0.0 } }
    if deep == 0 { return 0.0 }
    list("EffectArray").iter().map(|e| scan(e, deep - 1)).fold(0.0, f32::max)
}
/// Where they were a loop ago.
static mut SEEN: (u32, Vec<(u32, [f32; 2])>) = (0, Vec::new());
unsafe fn seen_shots() -> Vec<Shot> {
    let (known, now) = (missiles(), super::super::super::LOOP);
    let seen = &mut *std::ptr::addr_of_mut!(SEEN);
    let (mut are, mut all) = (Vec::new(), Vec::new());
    for tag in tags() {
        let Ok(u) = there(tag) else { continue };
        let kind = r16((r64(if r8(u + 0x3a) & 4 != 0 { u + 0x20 } else { u + 0x18 }) & !0x1f) + 2);
        let (Some(reach), Some(red)) = (known.get(&kind), red(r8(u + 0x44))) else { continue };
        let at = place_of(tag);
        are.push((tag, at));
        if seen.0 + 1 != now { continue }
        let Some(before) = seen.1.iter().find(|w| w.0 == tag).map(|w| w.1) else { continue };
        let far = away(at, before);
        if far > 0.05 { all.push(Shot { red, at, way: [(at[0] - before[0]) / far, (at[1] - before[1]) / far], speed: far * A_SECOND, reach: *reach }) }
    }
    *seen = (now, are);
    all
}

/// Before every loop. The strings and points it asks for are given back by who calls.
pub unsafe fn before() {
    blows();
    if led().is_empty() { return }
    if !led().iter().any(|one| one.habit.dodge.is_some()) { all_go(&[]); return }
    let shots = seen_shots();
    all_go(&shots)
}
unsafe fn all_go(shots: &[Shot]) {
    let mut all = std::mem::take(led());
    for one in &mut all { one.goes_on(shots) }
    *led() = all;
}
/// The hero of a player who can be fought, and himself.
unsafe fn alive(player: u8) -> Option<Body> {
    let tag = fighter(player)?;
    let u = there(tag).ok()?;
    (in_play(u) && native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 != 0).then(|| body(tag))
}
unsafe fn prey_of(player: u8, of: u8, at: [f32; 2]) -> Option<Body> {
    if of != 0 { return alive(of) }
    (1..=10u8).filter(|p| red(*p) != red(player)).filter_map(|p| alive(p)).min_by(|a, b| away(a.at, at).total_cmp(&away(b.at, at)))
}
impl Led {
    unsafe fn goes_on(&mut self, sky: &[Shot]) {
        let now = super::super::super::LOOP;
        let (player, Some(side)) = (self.player, red(self.player)) else { return };
        self.struck();
        let Some(me) = alive(player) else { (self.state.on, self.state.to, self.state.bow) = (None, None, None); return };
        let casting = !matches!(does(me.tag).as_str(), "" | "move" | "attack" | "stop" | "holdPosition" | "HoldFire");
        if casting { return self.state.said = (0, me.at) } // what he casts he casts to the end
        let speed = property(me.tag, SPEED);
        if speed > 0.5 { if let Some(to) = self.steps_aside(sky, side, &me, speed) { return self.walk(&me, to, true) } }
        if self.casts(&me) { return }
        if self.strikes(&me) { return }
        if speed <= 0.5 { return }
        match self.goes(&me) {
            Some(to) => { let to = self.on_the_leash(to); if away(me.at, to) > 0.4 { self.walk(&me, to, false) } }
            None => if self.habit.attack.is_none() && now % 16 == u32::from(player) && does(me.tag).as_str() == "attack" { give(me.tag, "stop", Target::None) },
        }
    }
    fn on_the_leash(&self, to: [f32; 2]) -> [f32; 2] {
        let Some([x, y, r]) = self.habit.leash else { return to };
        let far = away(to, [x, y]);
        if far <= r { to } else { [x + (to[0] - x) * r / far, y + (to[1] - y) * r / far] }
    }
    unsafe fn walk(&mut self, me: &Body, to: [f32; 2], at_once: bool) {
        let now = super::super::super::LOOP;
        let (when, last) = self.state.said;
        if away(last, to) < 0.3 && does(me.tag) == "move" { return }
        if !at_once && when != 0 && now < when + SAID { return }
        self.state.said = (now, to);
        give(me.tag, "move", Target::Point(to))
    }
    /// Out of what would hit him, if he sees it in time and is good enough at it.
    unsafe fn steps_aside(&mut self, sky: &[Shot], side: bool, me: &Body, speed: f32) -> Option<[f32; 2]> {
        let (share, react) = self.habit.dodge?;
        let now = super::super::super::LOOP;
        let ground = there(me.tag).ok().and_then(|u| Ground::of(u));
        let to = out_of(sky, side, me.at, me.radius, speed).or_else(|| ground.as_ref().and_then(|g| out_of_the_fire(self.player, g, me, side)));
        if self.state.saw.is_none() && to.is_some() { tell(self.player, "sees".into()) }
        match (&mut self.state.saw, to) {
            (Some((_, last, _)), Some(_)) => *last = now,
            // the next one is another danger
            (Some((_, last, _)), None) => { if now > *last + 6 { self.state.saw = None } return None }
            (None, Some(_)) => self.state.saw = Some((now, now, chance(self.player, 1) * 100.0 < share)),
            (None, None) => return None,
        }
        let (since, _, heeds) = self.state.saw?;
        if heeds && now >= since + react { to } else { None }
    }
    /// What was cast at somebody has struck him: an effect that is no weapon's has hurt him, or he is held.
    unsafe fn struck(&mut self) {
        let now = super::super::super::LOOP;
        let player = self.player;
        let mut last = None;
        self.state.out.retain(|(since, until, whom, slot)| {
            if there(*whom).is_err() { return false }
            let hit = (*std::ptr::addr_of!(BLOWS)).iter().any(|b| b.whom == *whom && b.by == player && !b.weapon && !b.heals && b.at >= *since) || now > *since + 1 && held(*whom) > 0.1;
            if hit { tell(player, format!("hit {slot}")); last = Some(true) } else if now >= *until { tell(player, format!("miss {slot}")); last = Some(false) }
            !hit && now < *until
        });
        if last.is_some() { self.state.struck = last }
    }
    /// True: the combo goes on and nothing else is done in this loop.
    unsafe fn casts(&mut self, me: &Body) -> bool {
        let now = super::super::super::LOOP;
        if self.state.on.is_none() {
            let ready = self.habit.combos.iter().enumerate().find(|(k, combo)| self.state.next.get(*k).is_some_and(|next| now >= *next) && prey_of(self.player, combo.of, me.at).is_some_and(|prey| away(prey.at, me.at) <= combo.range && self.could(me, &prey, combo.steps.first())));
            let Some((k, _)) = ready else { return false };
            if self.habit.fresh {
                let _ = script("libGame_gf_HeroRefreshCooldowns", &[self.player as u64, 1]);
                native(UNIT_PROPERTY, &[&(me.tag as u64) as *const u64 as u64, ENERGY_PART, fixed(100.0)]);
            }
            (self.state.struck, self.state.drawn) = (None, None);
            self.state.on = Some((k, 0, now, false));
        }
        let Some((k, step, since, given)) = self.state.on else { return false };
        let combo = self.habit.combos[k].clone();
        let (Some(what), Some(prey)) = (combo.steps.get(step), prey_of(self.player, combo.of, me.at)) else { return self.is_over(k, step >= combo.steps.len()) };
        let goes_on = |me: &mut Self| { me.state.on = Some((k, step + 1, now, false)); true };
        match what {
            Move::Wait(long) => if now >= since + (long * A_SECOND) as u32 { goes_on(self) } else { false },
            Move::Held => if held(prey.tag) > 0.1 { goes_on(self) } else if now > since + PATIENCE { self.is_over(k, false) } else { false },
            Move::Hit => match self.state.struck { Some(true) => goes_on(self), Some(false) => self.is_over(k, false), None => if now > since + PATIENCE * 2 { self.is_over(k, false) } else { false } },
            // the order was given in the loop before and he does not cast any more
            Move::Press { .. } if given => goes_on(self),
            // what he has put there a moment ago may not stand yet
            Move::Press { at: 'o', .. } if self.other(&prey).is_none() => if now > since + SAID * 2 { goes_on(self) } else { false },
            Move::Press { slot, at, away: thrown } => {
                match self.press(me, &prey, slot, *at, *thrown, combo.aim) {
                    Pressed::Given => { self.state.on = Some((k, step, now, true)); true }
                    pressed if now > since + if pressed == Pressed::Draws { DRAWS } else { TRIED } => { self.lets_down(); goes_on(self) }
                    // who draws walks on
                    _ => false,
                }
            }
        }
    }
    /// Whether the button a combo begins with is one for this moment.
    unsafe fn could(&self, me: &Body, prey: &Body, first: Option<&Move>) -> bool {
        let Some(Move::Press { slot, at: 'p' | 'u', .. }) = first else { return true };
        red(self.player) == red(there(prey.tag).map_or(0, |u| r8(u + 0x44))) || button(me.tag, slot).is_none_or(|(ability, ..)| suits(me, prey, &ability))
    }
    unsafe fn is_over(&mut self, k: usize, whole: bool) -> bool {
        let every = self.habit.combos[k].every * A_SECOND;
        // not on the beat: between 0.8 and 1.2 of it
        self.state.next[k] = super::super::super::LOOP + (every * (0.8 + 0.4 * chance(self.player, 2))) as u32;
        self.state.on = None;
        self.lets_down();
        tell(self.player, if whole { "combo".into() } else { "broken".into() });
        false
    }
    /// Whom else to throw at: the enemy hero nearest to the prey, else the newest thing of his own that stands there; and where the prey is drawn by it.
    unsafe fn other(&self, prey: &Body) -> Option<([f32; 2], [f32; 2])> {
        let near = |at: [f32; 2]| away(at, prey.at) < NEAR;
        let hero = (1..=10u8).filter(|p| red(*p) != red(self.player)).filter_map(|p| alive(p)).filter(|one| one.tag != prey.tag && near(one.at)).min_by(|a, b| away(a.at, prey.at).total_cmp(&away(b.at, prey.at)));
        if let Some(one) = hero { return Some((one.at, [(one.at[0] + prey.at[0]) / 2.0, (one.at[1] + prey.at[1]) / 2.0])) }
        let own = |tag: &u32| there(*tag).is_ok_and(|u| r8(u + 0x44) == self.player && in_play(u)) && {
            let cell = &(*tag as u64) as *const u64 as u64;
            let kind = string(passing(native(UNIT_TYPE, &[cell]) as u64) as u32);
            native(UNIT_ALIVE, &[cell]) as u8 != 0 && ![MISSILE, HERO].iter().any(|flag| native(TYPE_FLAG, &[text(&kind), *flag]) as u8 != 0) && near(place_of(*tag))
        };
        tags().into_iter().find(own).map(|tag| (place_of(tag), place_of(tag))) // the game's list has the newest first
    }
    /// Still to be drawn before it reaches so far. Begins it, and again when something has broken it off.
    unsafe fn draws(&mut self, me: &Body, ability: &str, far: f32) -> bool {
        let Some(bow) = bow_of(me.tag, ability) else { return false };
        if self.state.bow.as_deref() != Some(ability) || !bow.keeps.iter().all(|b| lies_on(me.tag, b)) {
            self.state.bow = Some(ability.to_owned());
            push(me.tag, &bow.begins);
            tell(self.player, format!("draws {ability}"));
            return true
        }
        let goes = bow.launch.as_ref().map_or(0.0, |launch| number(&string(passing(native(FIELD, &[EFFECTS, text(launch), text("ImpactLocation.ProjectionDistanceScale"), self.player as u64]) as u64) as u32)));
        let waits = goes < far && bow.grows.iter().any(|b| lies_on(me.tag, b));
        if !waits { tell(self.player, format!("drawn {goes:.1} of {far:.1}")) }
        waits
    }
    /// What he draws and will not let go any more is put down.
    unsafe fn lets_down(&mut self) {
        let Some(ability) = self.state.bow.take() else { return };
        if let (Some(tag), Some(Some(bow))) = (fighter(self.player), (*std::ptr::addr_of!(BOWS)).as_ref().and_then(|all| all.get(&ability))) { if there(tag).is_ok() { push(tag, &bow.ends) } }
    }
    /// The button of a slot at whom it is meant for: at where he will be, as well as this one aims.
    unsafe fn press(&mut self, me: &Body, prey: &Body, slot: &str, at: char, thrown: bool, aim: f32) -> Pressed {
        let Some((ability, index, what)) = button(me.tag, slot) else { return Pressed::No };
        let Ok(u) = there(me.tag) else { return Pressed::No };
        if !self.could(me, prey, Some(&Move::Press { slot: slot.to_owned(), at, away: thrown })) { return Pressed::No }
        let far = away(me.at, prey.at);
        // no time in the table: it strikes at once, or something of its own waits first (Mephisto's skull hangs in the air before it flies)
        let told = arrives(&ability, far).filter(|long| *long > 0.0);
        let (long, grace) = (told.unwrap_or(0.35), if told.is_some() { 0.8 } else { 1.6 });
        let way = passing(native(VELOCITY, &[&(prey.tag as u64) as *const u64 as u64]) as u64);
        let go = [POINT_X, POINT_Y].map(|n| native(n, &[way]) as i32 as f32 / 4096.0);
        // who aims badly also strikes beside
        let off = (100.0 - aim) / 100.0 * 2.2 * chance(self.player, 3);
        let beside = way_of(chance(self.player, 4) * std::f32::consts::TAU);
        let other = if at == 'o' { self.other(prey) } else { None };
        let to = match (at, other, self.state.drawn) {
            ('s', ..) => me.at,
            ('b', ..) => { let k = BESIDE.min(far * 0.6) / far.max(0.1); [prey.at[0] + (me.at[0] - prey.at[0]) * k, prey.at[1] + (me.at[1] - prey.at[1]) * k] }
            ('o', Some((one, _)), _) => one,
            ('a', _, Some(drawn)) => drawn,
            _ => [prey.at[0] + go[0] * long * aim / 100.0 + beside[0] * off, prey.at[1] + go[1] * long * aim / 100.0 + beside[1] * off],
        };
        let toward = |k: f32| { let d = far.max(0.1); [to[0] + (me.at[0] - prey.at[0]) / d * k, to[1] + (me.at[1] - prey.at[1]) / d * k] };
        let mut targets = match at { 'b' | 'o' => vec![Target::Point(to)], 'u' => vec![Target::Unit(prey.tag)], 's' => vec![Target::None, Target::Unit(me.tag), Target::Point(me.at)], _ => vec![Target::Point(to), Target::Unit(prey.tag), Target::None, Target::Unit(me.tag)] };
        if let Some(drawn) = vector(me.tag, &ability, index, to, toward(if thrown { -6.0 } else { 6.0 })) { targets.insert(0, drawn) }
        for target in targets {
            let order = match target {
                Target::None => native(ORDER, &[what]) as u64,
                Target::Point(p) => native(ORDER_POINT, &[what, point(p)]) as u64,
                Target::Vector(a, b) | Target::VectorPlace([a @ .., _], [b @ .., _]) => { let order = native(ORDER_POINT, &[what, point(a)]); native(ORDER_VECTOR, &[order as u64, point(b)]); order as u64 }
                Target::Unit(t) => native(ORDER_UNIT, &[what, &(t as u64) as *const u64 as u64]) as u64,
                _ => continue,
            };
            passing(order);
            if thing(order) == 0 || verdict(u, order) != 0 { continue }
            if self.draws(me, &ability, away(me.at, to)) { return Pressed::Draws }
            self.state.bow = None;
            native(UNIT_ISSUE, &[&(me.tag as u64) as *const u64 as u64, order, 0]);
            tell(self.player, format!("cast {slot}"));
            if let Some((_, drawn)) = other { self.state.drawn = Some(drawn) }
            if !matches!(at, 's' | 'b') {
                let until = super::super::super::LOOP + ((long + grace) * A_SECOND) as u32;
                self.state.struck = None;
                self.state.out.push((super::super::super::LOOP, until, prey.tag, slot.to_owned()));
            }
            return Pressed::Given
        }
        Pressed::No
    }
    /// A shot when it is due and somebody is near enough; in between he walks. True: he is at it.
    unsafe fn strikes(&mut self, me: &Body) -> bool {
        let Some(of) = self.habit.attack else { return false };
        let Some(prey) = prey_of(self.player, of, me.at) else { return false };
        let cell = &(me.tag as u64) as *const u64 as u64;
        if native(WEAPONS, &[cell]) == 0 || gap(me, &prey) > me.reach + 0.1 { return false }
        let (period, left) = (period(cell), left(cell));
        let weapon = string(passing(native(WEAPON_IS, &[cell, 1]) as u64) as u32);
        let swings = number(&field(WEAPONS_OF, &weapon, "DamagePoint"));
        if left > 2.0 / A_SECOND && !(left > 0.0 && period - left < swings + 1.0 / A_SECOND) { return false }
        self.state.said = (0, me.at);
        if target_of(me.tag) != prey.tag || does(me.tag) != "attack" { give(me.tag, "attack", Target::Unit(prey.tag)) }
        true
    }
    unsafe fn goes(&mut self, me: &Body) -> Option<[f32; 2]> {
        let now = super::super::super::LOOP;
        let player = self.player;
        let moves = self.habit.moves.clone();
        let is_there = self.state.to.is_none_or(|to| away(to, me.at) < 0.8) || now > self.state.since + 64;
        let free = |at: [f32; 2]| native(PASSABLE, &[point(at)]) as u8 != 0;
        let mut chosen = |me: &mut Self, ways: &dyn Fn(u32) -> [f32; 2]| {
            if is_there { if let Some(to) = (0..8).map(|k| ways(k)).find(|to| free(*to)) { (me.state.to, me.state.since) = (Some(to), now) } }
            me.state.to
        };
        match &moves {
            Moves::Stand => None,
            Moves::Wander([x, y, r]) => chosen(self, &|k| { let (far, way) = (r * chance(player, 10 + k).sqrt(), way_of(chance(player, 20 + k) * std::f32::consts::TAU)); [x + way[0] * far, y + way[1] * far] }),
            Moves::Box([x, y, w, h]) => chosen(self, &|k| [x + (chance(player, 10 + k) - 0.5) * w, y + (chance(player, 20 + k) - 0.5) * h]),
            Moves::Route { turn, points } => {
                let last = points.len() - 1;
                if away(points[self.state.point.min(last)], me.at) < 1.0 {
                    let s = &mut self.state;
                    match (*turn, s.point >= last, s.back) {
                        ('l', true, _) => s.point = 0,
                        ('o', true, _) => return None,
                        ('b', true, false) => (s.back, s.point) = (true, last.saturating_sub(1)),
                        ('b', _, true) => if s.point == 0 { (s.back, s.point) = (false, 1.min(last)) } else { s.point -= 1 },
                        _ => s.point += 1,
                    }
                }
                Some(points[self.state.point.min(last)])
            }
            Moves::Chase(of) => prey_of(player, *of, me.at).filter(|prey| gap(me, prey) > 0.5).map(|prey| prey.at),
            Moves::Flee(of) => prey_of(player, *of, me.at).filter(|prey| away(prey.at, me.at) < 14.0).and_then(|prey| back(me, &prey)),
            Moves::Guard { whom, from, far } => {
                let (one, enemy) = (alive(*whom)?, prey_of(player, *from, me.at)?);
                let d = away(one.at, enemy.at).max(0.1);
                Some([one.at[0] + (enemy.at[0] - one.at[0]) / d * far, one.at[1] + (enemy.at[1] - one.at[1]) / d * far])
            }
            Moves::Strafe(of) => { let prey = prey_of(player, *of, me.at)?; self.across(me, &prey) }
            Moves::Keep { of, near, far } => {
                let prey = prey_of(player, *of, me.at)?;
                let is = away(prey.at, me.at);
                if is < *near { self.state.to = None; back(me, &prey) } else if is > *far { self.state.to = None; Some(prey.at) } else { self.across(me, &prey) }
            }
        }
    }
    /// To and fro across the line to him, never as long as he can count on.
    unsafe fn across(&mut self, me: &Body, prey: &Body) -> Option<[f32; 2]> {
        let now = super::super::super::LOOP;
        if self.state.to.is_none() || now >= self.state.since { 
            self.state.back = if chance(self.player, 5) < 0.8 { !self.state.back } else { self.state.back };
            (self.state.since, self.state.to) = (now + 5 + (chance(self.player, 6) * 14.0) as u32, Some(me.at));
        }
        let turn = angle(prey.at[1] - me.at[1], prey.at[0] - me.at[0]) + std::f32::consts::FRAC_PI_2;
        for side in [self.state.back, !self.state.back] {
            let way = way_of(if side { turn } else { turn + std::f32::consts::PI });
            if is_free(me.at, way, 1.5) { self.state.back = side; return Some([me.at[0] + way[0] * 3.0, me.at[1] + way[1] * 3.0]) }
        }
        None
    }
}
/// What a hero has at a slot now: the ability, the command's number and the command. As `press` of tactics.rs finds it.
unsafe fn button(tag: u32, slot: &str) -> Option<(String, u8, u64)> {
    let cell = &(tag as u64) as *const u64 as u64;
    let kind = string(passing(native(UNIT_TYPE, &[cell]) as u64) as u32);
    let list = "CardLayouts[0].LayoutButtons";
    for k in 0..native(COUNT, &[UNITS, text(&kind), text(list), ANY]) {
        let of = |name: &str| field(UNITS, &kind, &format!("{list}[{k}].{name}"));
        if of("Slot") != slot { continue }
        let Some((ability, index)) = command(&of("AbilCmd")) else { continue };
        let what = passing(native(ABILITY, &[text(&ability), index as u64]) as u64);
        if what == 0 || [HIDDEN, DISABLED].iter().any(|s| native(COMMAND_STATE, &[cell, what, *s]) as u8 != 0) { continue }
        return Some((ability, index, what))
    }
    // a trait that is a button only once it is earned stands not in the layout but among the hero's abilities (KelThuzadGlacialSpike)
    if slot != "Trait" { return None }
    let hero = names(HEROES).into_iter().find(|h| field(HEROES, h, "Unit") == kind)?;
    (0..native(COUNT, &[HEROES, text(&hero), text("HeroAbilArray"), ANY])).find_map(|k| {
        let of = |name: &str| field(HEROES, &hero, &format!("HeroAbilArray[{k}].{name}"));
        let ability = of("Abil");
        if ability.is_empty() || of("Flags[Trait]") != "1" { return None }
        let what = passing(native(ABILITY, &[text(&ability), 0]) as u64);
        (what != 0 && ![HIDDEN, DISABLED].iter().any(|s| native(COMMAND_STATE, &[cell, what, *s]) as u8 != 0)).then_some((ability, 0, what))
    })
}
#[cfg(test)]
mod tests {
    #[test]
    fn a_line_is_read() {
        let habit = super::read("box 10 20 8 6; dodge 70 4; cast 1 6 90 10 Ability2>away wait0.3 Ability1 held Heroic@unit; attack 0; leash 10 20 9").unwrap();
        assert_eq!((habit.combos[0].steps.len(), habit.attack, habit.dodge), (5, Some(0), Some((70.0, 4))));
        assert_eq!(super::read("guard 2 0 1.5").unwrap().moves, super::Moves::Guard { whom: 2, from: 0, far: 1.5 });
        assert!(super::read("stand; cast 1 6 90 10 Ability3 hit Trait@between Ability3@other Ability2@again").is_ok() && super::read("cast 1 6 90 10 Ability3@nowhere").is_err());
        assert!(super::read("jump 3").is_err() && super::read("wander 1 2").is_err() && super::read("cast 1 5 50 9").is_err() && super::read("keep 11 1 2").is_err());
        assert_eq!(super::read("route back 1,2 3,4").unwrap().moves, super::Moves::Route { turn: 'b', points: vec![[1.0, 2.0], [3.0, 4.0]] });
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
