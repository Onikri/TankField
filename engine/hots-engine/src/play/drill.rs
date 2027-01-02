//! Habits: what a hero of a training does over and over, told in one line (`Command::Behave`). He walks at random in a place, goes a route, keeps
//! a distance, steps out of missiles as well and as quickly as he is told to, and tries one and the same combo again and again, so that somebody can
//! practise against it. Neither the game's tree nor our own rules (hands.rs) lead him meanwhile.
//!
//! The line is parts between `;`:
//!   stand | wander X Y R | box X Y W H | route loop|back|once X,Y X,Y... | keep P NEAR FAR | chase P | flee P [FAR] (only while he is nearer than so) | strafe P
//!   guard P Q FAR (stands so far from P toward Q: what Q throws at P hits him first)
//!   leash X Y R | dodge SHARE REACT | attack P [LEAST] (0: the nearest; not while he is nearer than so, edge to edge) | fresh 0|1 (cooldowns and mana as new before a combo; 1 if nothing is said)
//!   if CONDITION cast|hold MOVES [& attack P [LEAST]]   (the first one that is so holds: he moves and shoots as it says; hold: and does no combos)
//!     CONDITION: weak P PERCENT (less life than so; P 0: he himself) | near P FAR | far P FAR (the hero of P, 0: the nearest enemy, is nearer or further)
//!   cast P EVERY AIM RANGE STEP...    P 0: the nearest; EVERY in seconds; AIM in percent; RANGE in cells, or LEAST-RANGE: not from nearer either
//! A step: Ability1 [@self|@unit|@between|@other|@again] [>away] (the last: what is thrown in a direction goes away from him, not to him). @between: between
//! him and the prey; @other: at another enemy hero near the prey, else at what he has put there himself, and without either the step is left out; @again:
//! where the @other before it has drawn the prey, else at the prey. wait0.5, held (goes on once the prey
//! is held), hit (once the step before has struck). held and hit give the combo up after `PATIENCE`.
//!
//! Several heroes with one combo between them (the client's wombo-combos). `once SECONDS`: the first combo begins after so long and is done one time; he
//! stands until `go` or until it is over, then he moves, shoots and does the other combos. Its steps besides: afterP.SLOT (goes on once player P has used
//! that button since this was told; in a combo that is done again and again, since it has begun), nearR or nearR@P (walks until he is so near to the prey or to P), use (the right click on what an ally has set up
//! for it: a portal, a ship; till he is somewhere else), go; and SLOT@P (at the hero of player P), SLOT@most
//! (at the place with the most enemy heroes).
//! `judge WINDOW`: his own hands lead him, and nothing is ordered. It is told when his turn to press comes (now SLOT), and whether he did in so many
//! seconds (did, late), too soon (early), or at the wrong one (wrong); his first combo is over with it, `combo` or `broken`.
//!
//! A button is pressed only where it does what it is there for (`suits`): what strikes, no further away than it reaches; what heals him, once he lacks as
//! much as it gives; what else he does to himself, in a fight. A combo waits for that with its first step; of the others, one that does not suit is left out.
//!
//! What the data make him draw before he lets it go (TargetingEnterEffect: Hanzo's bow) he draws, walking, until it reaches whom it is meant for.
//!
//! What is by chance comes from the loop and the player alone, and all it remembers goes back with the match (`keep`, `put_back`).
use super::*;

const PATIENCE: u32 = 28;
/// So long is somebody else's turn waited for, and so long does he walk to where he is to be.
const WAITED: u32 = 30 * 16;
const WALKED: u32 = 8 * 16;
/// An ability that cannot be cast yet is tried for so long.
const TRIED: u32 = 20;
/// An order to walk is said again no more often than this.
const SAID: u32 = 3;
/// So far from the prey is the other one looked for, and so far from the prey is put what comes between.
const NEAR: f32 = 12.0;
const BESIDE: f32 = 4.0;
/// What a condition has set off goes on for so long at least: at its very edge he would turn about at every loop.
const MINDED: u32 = 16;

#[derive(Clone, Debug, PartialEq)]
enum Moves { Stand, Wander([f32; 3]), Box([f32; 4]), Route { turn: char, points: Vec<[f32; 2]> }, Keep { of: u8, near: f32, far: f32 }, Chase(u8), Flee(u8, f32), Strafe(u8), Guard { whom: u8, from: u8, far: f32 } }
#[derive(Clone, Debug, PartialEq)]
enum Move { Press { slot: String, at: char, away: bool }, Wait(f32), Held, Hit, After { player: u8, slot: String }, Near { far: f32, of: u8 }, Use, Go }
/// `Press::at` of the hero of a player: letters from 'A' on.
fn of_player(at: char) -> Option<u8> { at.is_ascii_uppercase().then(|| at as u8 - b'A' + 1) }
#[derive(Clone, Debug, PartialEq)]
struct Combo { of: u8, every: f32, aim: f32, least: f32, range: f32, steps: Vec<Move> }
#[derive(Clone, Debug, PartialEq)]
struct Habit { rules: Vec<Rule>, moves: Moves, leash: Option<[f32; 3]>, dodge: Option<(f32, u32)>, attack: Option<u8>, apart: f32, fresh: bool, once: Option<f32>, judge: Option<f32>, siege: Option<[f32; 2]>, combos: Vec<Combo> }
/// What he does instead while something is so.
#[derive(Clone, Debug, PartialEq)]
struct Rule { when: Sees, casts: bool, moves: Moves, attack: Option<u8>, apart: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sees { Weak(u8, f32), Near(u8, f32), Far(u8, f32) }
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
    /// He may move and shoot now (`once`). When it was told; the last loop in which he has done what he should have; whom his last order with an ability was for.
    loose: bool, told: u32, did: u32, last: Option<(String, u32)>,
    /// Where he was a loop ago, while he is to go through something (`Move::Use`).
    was: Option<[f32; 2]>,
    /// The rule that holds now, and since when it is that one or none; since when the combo that goes on does.
    rule: Option<usize>, turned: u32, began: u32,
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
        // it meets the edge of whom it strikes, not his middle; what is drawn first reaches the further the longer it is drawn
        Some(Figure::Line { long, .. }) => far - prey.radius < long || bow_of(me.tag, ability).is_some(),
        None if class(ABILITIES, ability) != INSTANT => { let long = flies(&field(ABILITIES, ability, "Effect[0]"), 5); long <= 0.0 || far - prey.radius < long || bow_of(me.tag, ability).is_some() }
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
/// Whose weapon is told of at every loop (`behave 0 watch PLAYER`); 0: nobody's.
static mut WATCHED: u8 = 0;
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
/// What the weapon of the watched hero does in this loop, while there is an enemy hero: it reloads, or it could shoot and does not. Loops in which he casts
/// or is held are told only when it reloads: he could not shoot then. Of several weapons (Fenix has two with one cooldown) any one that reloads counts.
unsafe fn weapon() {
    if WATCHED == 0 { return }
    let Some(me) = alive(WATCHED) else { return };
    let Some(prey) = prey_of(WATCHED, 0, me.at) else { return };
    let cell = &(me.tag as u64) as *const u64 as u64;
    let many = native(WEAPONS, &[cell]) as u64;
    if many == 0 { return }
    let reloads = (1..=many).any(|k| native(PERIOD_LEFT, &[cell, k]) as i32 > 0);
    if !reloads && (is_casting(me.tag) || held(me.tag) > 0.1 || weapon_of(me.tag).is_none()) { return }
    live::say(live::Event::Weapon { player: WATCHED, reloads, near: gap(&me, &prey) <= me.reach + 0.1, at: super::super::super::LOOP })
}
unsafe fn is_casting(tag: u32) -> bool { !matches!(does(tag).as_str(), "" | "move" | "attack" | "stop" | "holdPosition" | "HoldFire") }
unsafe fn led() -> &'static mut Vec<Led> { &mut *std::ptr::addr_of_mut!(LED) }

pub type Were = (Vec<Led>, bool, (u32, Vec<(u32, [f32; 2])>), u8, (Vec<Call>, Vec<Eye>));
pub unsafe fn forget() { (LED, TOLD, BLOWS, MISSILES, SEEN, BOWS, WATCHED, CALLS, EYES) = (Vec::new(), false, Vec::new(), None, (0, Vec::new()), None, 0, Vec::new(), Vec::new()) }
pub unsafe fn keep() -> Were { (led().clone(), TOLD, (*std::ptr::addr_of!(SEEN)).clone(), WATCHED, ((*std::ptr::addr_of!(CALLS)).clone(), (*std::ptr::addr_of!(EYES)).clone())) }
pub unsafe fn put_back(were: Were) { (LED, TOLD, BLOWS, SEEN, WATCHED, CALLS, EYES) = (were.0, were.1, Vec::new(), were.2, were.3, were.4.0, were.4.1) }
pub unsafe fn is_led(player: u8) -> bool { led().iter().any(|l| l.player == player && l.habit.judge.is_none()) }

/// An empty line: he has no habit any more.
pub unsafe fn behave(player: u8, how: &str) -> Result<(), String> {
    if player == 0 {
        let mut words = how.split_whitespace();
        TOLD = words.next() == Some("watch");
        WATCHED = words.next().filter(|_| TOLD).and_then(|p| p.parse().ok()).filter(|p| *p <= 10).unwrap_or(0);
        return Ok(())
    }
    let new = if how.trim().is_empty() { None } else { Some(read(how)?) };
    // what he has thrown flies on, whatever he does now
    let out = led().iter_mut().find(|l| l.player == player).map(|was| { was.lets_down(); std::mem::take(&mut was.state.out) }).unwrap_or_default();
    led().retain(|l| l.player != player);
    let is_his_own = new.as_ref().is_some_and(|habit| habit.judge.is_some());
    if let Some(tag) = fighter(player).filter(|_| !is_his_own) { set(tag, HANDS, false); give(tag, "stop", Target::None) }
    // what "stop" does not end (Stukov's arm) is ended by the button that lies there as long as it lasts: the data call the ability its parent
    if let Some(tag) = fighter(player).filter(|tag| !is_his_own && new.as_ref().is_some_and(|habit| habit.once.is_some()) && is_casting(*tag)) {
        let doing = does(tag);
        let ends = ["Ability1", "Ability2", "Ability3", "Heroic", "Trait"].iter().filter_map(|slot| button(tag, slot)).find(|(ability, ..)| *ability != doing && field(ABILITIES, ability, "ParentAbil") == doing);
        if let Some((ability, ..)) = ends { give(tag, &ability, Target::None) }
    }
    if let Some(habit) = new {
        // the first combo after half its time, so that nobody is struck at the first loop
        let now = super::super::super::LOOP;
        let mut next: Vec<u32> = habit.combos.iter().map(|c| now + (c.every * A_SECOND * 0.5) as u32).collect();
        if let (Some(after), Some(first)) = (habit.once, next.first_mut()) { *first = now + (after * A_SECOND) as u32 }
        (*std::ptr::addr_of_mut!(EYES)).retain(|eye| eye.player != player);
        led().push(Led { player, habit, state: State { next, out, told: now, did: now, ..State::default() } });
        led().sort_by_key(|l| l.player);
    }
    Ok(())
}
fn read(how: &str) -> Result<Habit, String> {
    let mut habit = Habit { rules: Vec::new(), moves: Moves::Stand, leash: None, dodge: None, attack: None, apart: f32::MIN, fresh: true, once: None, judge: None, siege: None, combos: Vec::new() };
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
            "flee" => habit.moves = Moves::Flee(p(1)?, if w.len() > 2 { n(2)? } else { 14.0 }),
            "strafe" => habit.moves = Moves::Strafe(p(1)?),
            "guard" => habit.moves = Moves::Guard { whom: p(1)?, from: p(2)?, far: n(3)? },
            "leash" => habit.leash = Some([n(1)?, n(2)?, n(3)?]),
            "dodge" => habit.dodge = Some((n(1)?, n(2)?.max(0.0) as u32)),
            "attack" => (habit.attack, habit.apart) = (Some(p(1)?), if w.len() > 2 { n(2)? } else { f32::MIN }),
            "once" => habit.once = Some(n(1)?.max(0.0)),
            "judge" => habit.judge = Some(n(1)?.max(0.1)),
            "fresh" => habit.fresh = n(1)? != 0.0,
            "siege" => habit.siege = Some([n(1)?, n(2)?]),
            "if" => {
                let (of, far) = (p(2)?, n(3)?);
                let when = match w.get(1) { Some(&"weak") => Sees::Weak(of, far), Some(&"near") => Sees::Near(of, far), Some(&"far") => Sees::Far(of, far), _ => return Err(wrong()) };
                let casts = match w.get(4) { Some(&"cast") => true, Some(&"hold") => false, _ => return Err(wrong()) };
                // the same words as of a habit, but only those for its feet and its weapon
                let words = w[5..].join(" ").replace('&', ";");
                let is_known = |part: &str| matches!(part.split_whitespace().next(), Some("stand" | "wander" | "box" | "route" | "keep" | "chase" | "flee" | "strafe" | "guard" | "attack"));
                if words.trim().is_empty() || !words.split(';').all(is_known) { return Err(wrong()) }
                let Habit { moves, attack, apart, .. } = read(&words)?;
                habit.rules.push(Rule { when, casts, moves, attack, apart });
            }
            "cast" => {
                let steps = w.get(5..).unwrap_or_default().iter().map(|s| Some(match *s {
                    "held" => Move::Held,
                    "hit" => Move::Hit,
                    "go" => Move::Go,
                    "use" => Move::Use,
                    s if s.starts_with("after") => { let (p, slot) = s[5..].split_once('.')?; Move::After { player: p.parse().ok().filter(|p| (1..=10).contains(p))?, slot: slot.to_owned() } }
                    s if s.starts_with("near") => { let (far, of) = s[4..].split_once('@').unwrap_or((&s[4..], "0")); Move::Near { far: far.parse().ok()?, of: of.parse().ok().filter(|p| *p <= 10)? } }
                    s if s.starts_with("wait") => Move::Wait(s[4..].parse().ok()?),
                    s => {
                        let (s, away) = s.strip_suffix(">away").map_or((s, false), |s| (s, true));
                        let (slot, at) = s.split_once('@').unwrap_or((s, ""));
                        Move::Press { slot: slot.to_owned(), at: match at { "" => 'p', "self" => 's', "unit" => 'u', "between" => 'b', "other" => 'o', "again" => 'a', "most" => 'm', p => (b'A' + p.parse::<u8>().ok().filter(|p| (1..=10).contains(p))? - 1) as char }, away }
                    }
                })).collect::<Option<Vec<_>>>().filter(|s| !s.is_empty()).ok_or_else(wrong)?;
                let between = w.get(4).and_then(|far| far.split_once('-')).and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))).filter(|(a, b)| a.is_finite() && b.is_finite());
                let (least, range) = match between { Some(both) => both, None => (0.0, n(4)?) };
                habit.combos.push(Combo { of: p(1)?, every: n(2)?.max(0.5), aim: n(3)?.clamp(0.0, 100.0), least, range, steps });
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
    weapon();
    if led().is_empty() { return }
    calls();
    if !led().iter().any(|one| one.habit.dodge.is_some()) { all_go(&[]); return }
    let shots = seen_shots();
    all_go(&shots)
}
unsafe fn all_go(shots: &[Shot]) {
    let mut all = std::mem::take(led());
    for one in &mut all { one.goes_on(shots) }
    *led() = all;
}
/// A player has used the button of a slot.
#[derive(Clone, Debug)]
pub struct Call { player: u8, slot: String, at: u32, sure: bool }
/// `known`: what lay there since he was told what to do: a button that changes to and fro (Morales in her medivac) is one change.
/// `counted`: until this loop the next use that is seen is one that has been counted already (`at_once`).
/// What is known of a button somebody waits for: its ability (another one may lie there once it is used), what was left of its cooldown a loop ago, and its charges.
#[derive(Clone, Debug)]
pub struct Eye { player: u8, slot: String, kind: u32, ability: String, index: u8, cooldown: f32, charges: i32, begun: bool, counted: u32, known: Vec<(u32, String)> }
static mut CALLS: Vec<Call> = Vec::new();
static mut EYES: Vec<Eye> = Vec::new();
const CHARGES: u32 = 0x2047ff0; // &unit, command, 2: what is left (UnitAbilityChargeInfo; look.rs)
/// Who has used what, of the buttons the habits wait for, whoever leads him: its cooldown has begun, a charge is gone, or he stands and casts it.
unsafe fn calls() {
    let now = super::super::super::LOOP;
    let mut wanted: Vec<(u8, String)> = Vec::new();
    for one in led().iter() {
        let own = one.habit.judge.is_some().then_some(one.player);
        for (k, step) in one.habit.combos.iter().enumerate().flat_map(|(k, c)| c.steps.iter().map(move |step| (k, step))) {
            let pair = match step { Move::After { player, slot } => (*player, slot.clone()), Move::Press { slot, .. } if k == 0 && own.is_some() => (one.player, slot.clone()), _ => continue };
            if !wanted.contains(&pair) { wanted.push(pair) }
        }
    }
    let (eyes, calls): (&mut Vec<Eye>, &mut Vec<Call>) = (&mut *std::ptr::addr_of_mut!(EYES), &mut *std::ptr::addr_of_mut!(CALLS));
    eyes.retain(|e| wanted.iter().any(|w| w.0 == e.player && w.1 == e.slot));
    for (player, slot) in wanted {
        // out of the world for a moment (in the medivac, in a stomach) his buttons are remembered: he may press one as soon as he is back
        let Some(me) = alive(player) else {
            if fighter(player).is_none_or(|tag| native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 == 0) { eyes.retain(|e| e.player != player) }
            continue
        };
        let cell = &(me.tag as u64) as *const u64 as u64;
        let sees = |ability: &str, index: u8| {
            let link = field(ABILITIES, ability, "Cost[0].Cooldown.Link");
            let what = passing(native(ABILITY, &[text(ability), index as u64]) as u64);
            (native(COOLDOWN, &[cell, text(&link)]) as i32 as f32 / 4096.0, if what == 0 { 0 } else { native(CHARGES, &[cell, what, 2]) as i32 / 4096 })
        };
        let k = match eyes.iter().position(|e| e.player == player && e.slot == slot) {
            Some(k) => k,
            None => {
                let Some((ability, index, _)) = button(me.tag, &slot) else { continue };
                let (cooldown, charges) = sees(&ability, index);
                let kind = kind_of(me.tag);
                eyes.push(Eye { player, slot: slot.clone(), kind, known: vec![(kind, ability.clone())], ability, index, cooldown, charges, begun: false, counted: 0 });
                continue
            }
        };
        let eye = &mut eyes[k];
        let (cooldown, charges) = sees(&eye.ability, eye.index);
        let way = passing(native(VELOCITY, &[cell]) as u64);
        let stands = [POINT_X, POINT_Y].iter().all(|n| (native(*n, &[way]) as i32).abs() < 410);
        let casts = does(me.tag) == eye.ability;
        // another button lies there: what has no cooldown of its own has made another of him (the blade is drawn, the mech is left)
        let lies = button(me.tag, &slot);
        let is_another = lies.as_ref().map_or(kind_of(me.tag) != eye.kind, |b| b.0 != eye.ability);
        let lies_here = lies.as_ref().map(|b| (kind_of(me.tag), b.0.clone()));
        let is_new = is_another && lies_here.as_ref().is_none_or(|one| !eye.known.contains(one));
        if let Some(one) = lies_here.filter(|one| !eye.known.contains(one)) { eye.known.push(one) }
        let sure = cooldown > eye.cooldown + 0.2 || charges < eye.charges || casts && stands && !eye.begun;
        let is = sure || is_new && !eye.begun;
        (eye.cooldown, eye.charges) = (cooldown, charges);
        // while its button changes to and fro (the medivac that waits for its passengers) it is one call
        let is_told = calls.iter().any(|c| c.player == player && c.slot == slot && now < c.at + A_SECOND as u32);
        let is_counted = is && !eye.begun && now <= std::mem::take(&mut eye.counted);
        if is && !eye.begun && !is_told && !is_counted { calls.push(Call { player, slot: slot.clone(), at: now, sure }); tell(player, format!("used {slot}")) }
        eye.begun = if is { true } else { eye.begun && (casts || cooldown > 0.0) };
        // another one lies there now, and it is ready: a hero of several forms
        if is_another { if let Some((ability, index, _)) = lies { let (cooldown, charges) = sees(&ability, index); *eye = Eye { player, slot, kind: kind_of(me.tag), ability, index, cooldown, charges, begun: false, counted: eye.counted, known: std::mem::take(&mut eye.known) } } }
    }
    calls.retain(|c| c.at <= now && now - c.at < 2 * WAITED);
}
const INTERACTS: &str = "SmartCommandUnitInteraction"; // the heroes' ability behind the right click on a unit
/// What an ally has set up to be used so, the nearest: the game marks it with a behavior.
unsafe fn usable(player: u8, at: [f32; 2]) -> Option<(u32, [f32; 2])> {
    tags().into_iter().filter(|tag| there(*tag).is_ok_and(|u| in_play(u) && red(r8(u + 0x44)) == red(player)) && lies_on(*tag, "UnitCanBeSmartCommandInteracted")).map(|tag| (tag, body(tag).at)).min_by(|a, b| away(a.1, at).total_cmp(&away(b.1, at)))
}
unsafe fn kind_of(tag: u32) -> u32 { passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32 }
unsafe fn called(player: u8, slot: &str, since: u32) -> Option<u32> { (*std::ptr::addr_of!(CALLS)).iter().find(|c| c.player == player && c.slot == slot && c.at > since).map(|c| c.at) }
/// The hero of a player who can be fought, and himself.
unsafe fn alive(player: u8) -> Option<Body> {
    let tag = fighter(player)?;
    let u = there(tag).ok()?;
    (in_play(u) && native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 != 0).then(|| {
        let me = body(tag);
        Body { reach: weapon_of(tag).map_or(me.reach, |k| range(tag, k)), ..me }
    })
}
const ENABLED: u32 = 0x205bd40; // &unit, from 1 (UnitWeaponIsEnabled)
unsafe fn range(tag: u32, k: u64) -> f32 { native(WEAPON_RANGE, &[&(tag as u64) as *const u64 as u64, k]) as i32 as f32 / 4096.0 }
/// Which of his weapons he strikes with from furthest, of those he can use now: Raynor's first one is for who stands beside him.
unsafe fn weapon_of(tag: u32) -> Option<u64> {
    let cell = &(tag as u64) as *const u64 as u64;
    (1..=native(WEAPONS, &[cell]) as u64).filter(|k| native(ENABLED, &[cell, *k]) as u8 != 0).max_by(|a, b| range(tag, *a).total_cmp(&range(tag, *b)).then(b.cmp(a)))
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
        if self.habit.judge.is_some() { return self.judged() }
        // out of the world for a moment (in a stomach, in the air): a combo that is done once goes on where it was
        let Some(me) = alive(player) else { if self.habit.once.is_none() { self.state.on = None } (self.state.to, self.state.bow) = (None, None); return };
        // his last button of a combo is pressed: what is held for as long as one likes (Stukov's arm) does not keep it open
        if let (Some(_), Some((0, step, _, true)), true) = (self.habit.once, self.state.on, is_casting(me.tag)) { if step + 1 == self.habit.combos[0].steps.len() && matches!(self.habit.combos[0].steps[step], Move::Press { .. }) { self.is_over(0, true); } }
        self.minds(&me);
        if is_casting(me.tag) { return self.state.said = (0, me.at) } // what he casts he casts to the end
        let speed = property(me.tag, SPEED);
        if speed > 0.5 { if let Some(to) = self.steps_aside(sky, side, &me, speed) { return self.walk(&me, to, true) } }
        if self.ways().3 && self.casts(&me) { return }
        if self.habit.once.is_some() && !self.state.loose { return }
        // there is something to take down: he goes there fighting as the game has it, whoever and whatever is on the way
        if let Some(at) = self.habit.siege { if does(me.tag) != "attack" || now % 32 == u32::from(player) { give(me.tag, "attack", Target::Point(at)) } return }
        if self.strikes(&me) { return }
        if speed <= 0.5 { return }
        match self.goes(&me) {
            Some(to) => { let to = self.on_the_leash(to); if away(me.at, to) > 0.4 { self.walk(&me, to, false) } }
            None => if self.ways().1.is_none() && now % 16 == u32::from(player) && does(me.tag).as_str() == "attack" { give(me.tag, "stop", Target::None) },
        }
    }
    /// Which rule holds now. Not in the one combo that counts: that he does whatever happens.
    unsafe fn minds(&mut self, me: &Body) {
        if self.habit.rules.is_empty() || self.habit.once.is_some() && !self.state.loose { return }
        let now = super::super::super::LOOP;
        let of = |p: u8| prey_of(self.player, p, me.at);
        let is = |when: &Sees| match *when {
            Sees::Weak(0, percent) => me.part * 100.0 < percent,
            Sees::Weak(p, percent) => alive(p).is_some_and(|one| one.part * 100.0 < percent),
            Sees::Near(p, far) => of(p).is_some_and(|one| away(one.at, me.at) < far),
            Sees::Far(p, far) => of(p).is_some_and(|one| away(one.at, me.at) > far),
        };
        let rule = self.habit.rules.iter().position(|rule| is(&rule.when));
        // one that stands before the one that holds is heeded at once
        let is_more = rule.is_some_and(|new| self.state.rule.is_none_or(|old| new < old));
        if rule == self.state.rule || !is_more && now < self.state.turned + MINDED { return }
        (self.state.rule, self.state.turned, self.state.to, self.state.said) = (rule, now, None, (0, me.at));
        tell(self.player, rule.map_or("minds".into(), |k| format!("minds {}", k + 1)));
        if !self.ways().3 { if let Some((k, ..)) = self.state.on { self.is_over(k, false); } }
    }
    /// How he moves now, whom he shoots at, not from nearer than what, and whether he does his combos.
    fn ways(&self) -> (&Moves, Option<u8>, f32, bool) {
        match self.state.rule.and_then(|k| self.habit.rules.get(k)) { Some(rule) => (&rule.moves, rule.attack, rule.apart, rule.casts), None => (&self.habit.moves, self.habit.attack, self.habit.apart, true) }
    }
    /// His own hands lead him: whether he does his part when it is his turn.
    unsafe fn judged(&mut self) {
        let now = super::super::super::LOOP;
        let (player, window) = (self.player, (self.habit.judge.unwrap_or(1.0) * A_SECOND) as u32);
        let Some(combo) = self.habit.combos.first().cloned() else { return };
        if self.state.on.is_none() {
            if self.state.next.first().is_none_or(|next| now < *next) { return }
            // one that comes again and again is counted from its own beginning
            self.state.began = if self.habit.once.is_some() { self.state.told } else { now };
            if self.habit.once.is_none() { self.state.did = self.state.did.max(now) }
            self.state.on = Some((0, 0, now, false));
        }
        let Some(me) = alive(player) else {
            if fighter(player).is_none_or(|tag| native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 == 0) { self.is_over(0, false); }
            return
        };
        let order = does(me.tag);
        if !matches!(order.as_str(), "" | "move" | "attack" | "stop" | "holdPosition" | "HoldFire") { self.state.last = Some((order, target_of(me.tag))) }
        // several steps may be over in one loop: a wait he does not need, a place he may come to by himself
        for _ in 0..combo.steps.len() + 1 {
            let Some((_, step, since, given)) = self.state.on else { return };
            let Some(what) = combo.steps.get(step) else { self.is_over(0, true); return };
            let next = Some((0, step + 1, now, false));
            let soon = window / 2;
            match what {
                Move::Go => self.state.on = next,
                Move::Use => {
                    if self.is_elsewhere(me.at) { tell(player, format!("did Use {:.1}", now.saturating_sub(since) as f32 / A_SECOND)); self.state.on = next; continue }
                    let is_there = usable(player, me.at).is_some();
                    if is_there && !given { tell(player, "now Use".into()); self.state.on = Some((0, step, now, true)) }
                    // he has to walk there as well
                    if now > since + if given { WALKED + window } else { WAITED } { tell(player, "late Use".into()); self.is_over(0, false); }
                    return
                }
                Move::Near { far, of } => {
                    // he may press from further away as well: then he need not come
                    let pressed = combo.steps[step..].iter().find_map(|step| if let Move::Press { slot, .. } = step { Some(slot) } else { None }).is_some_and(|slot| called(player, slot, self.state.did).is_some());
                    let there = match if *of == 0 { prey_of(player, combo.of, me.at) } else { alive(*of) } { Some(one) => away(one.at, me.at) <= *far + 0.5, None => true };
                    if there || pressed || now > since + WALKED { self.state.on = next } else {
                        if !given { tell(player, format!("near {of}")); self.state.on = Some((0, step, since, true)) }
                        return
                    }
                }
                Move::Wait(long) => if now >= since + (long * A_SECOND) as u32 { self.state.on = next } else { return self.is_early(&combo.steps[step..], now, soon) },
                Move::After { player: who, slot } => match called(*who, slot, self.state.began) {
                    Some(_) => self.state.on = next,
                    None if now > since + WAITED => { self.is_over(0, false); return }
                    None => return self.is_early(&combo.steps[step..], now, soon),
                },
                Move::Held => return,
                Move::Hit => match self.state.struck { Some(true) => self.state.on = next, Some(false) => { self.is_over(0, false); return } None => return },
                Move::Press { slot, at, .. } => {
                    if !given { tell(player, format!("now {slot}")); self.state.on = Some((0, step, since, true)) }
                    let Some(when) = called(player, slot, self.state.did) else {
                        if now > since + window { tell(player, format!("late {slot}")); self.is_over(0, false); }
                        return
                    };
                    let whom = of_player(*at).and_then(|p| fighter(p));
                    let ability = (*std::ptr::addr_of!(EYES)).iter().find(|e| e.player == player && e.slot == *slot).map(|e| e.ability.clone());
                    if let (Some(whom), Some((_, to))) = (whom, self.state.last.as_ref().filter(|last| Some(&last.0) == ability.as_ref() && last.1 != 0)) {
                        if *to != whom { tell(player, format!("wrong {slot}")); self.is_over(0, false); return }
                    }
                    tell(player, format!("did {slot} {:.1}", when.saturating_sub(since) as f32 / A_SECOND));
                    self.state.did = when;
                    if whom.is_none() { if let Some(prey) = prey_of(player, combo.of, me.at) { self.state.struck = None; self.state.out.push((when, now + 3 * A_SECOND as u32, prey.tag, slot.clone())) } }
                    self.state.on = next;
                }
            }
        }
    }
    /// He has pressed what comes next before its turn, and the turn has not come soon after.
    unsafe fn is_early(&mut self, left: &[Move], now: u32, soon: u32) {
        let Some(slot) = left.iter().find_map(|step| if let Move::Press { slot, .. } = step { Some(slot) } else { None }) else { return };
        let has = (*std::ptr::addr_of!(CALLS)).iter().any(|c| c.sure && c.player == self.player && c.slot == *slot && c.at > self.state.did && now > c.at + soon);
        if has { tell(self.player, format!("early {slot}")); self.is_over(0, false); }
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
            let one_by_one = self.habit.once.is_some();
            let ready = self.habit.combos.iter().enumerate().filter(|(k, _)| !one_by_one || (*k == 0) != self.state.loose).find(|(k, combo)| self.state.next.get(*k).is_some_and(|next| now >= *next) && prey_of(self.player, combo.of, me.at).is_some_and(|prey| (combo.least..=combo.range).contains(&away(prey.at, me.at)) && self.could(me, &prey, combo.steps.first())));
            let Some((k, _)) = ready else { return false };
            if self.habit.fresh && !one_by_one {
                let _ = script("libGame_gf_HeroRefreshCooldowns", &[self.player as u64, 1]);
                native(UNIT_PROPERTY, &[&(me.tag as u64) as *const u64 as u64, ENERGY_PART, fixed(100.0)]);
            }
            (self.state.struck, self.state.drawn) = (None, None);
            self.state.began = if one_by_one && k == 0 { self.state.told } else { now };
            self.state.on = Some((k, 0, now, false));
        }
        let Some((k, step, since, given)) = self.state.on else { return false };
        let combo = self.habit.combos[k].clone();
        let (Some(what), Some(prey)) = (combo.steps.get(step), prey_of(self.player, combo.of, me.at)) else {
            // nobody is left to do more to: what he has pressed already counts
            let is_pressed = given && matches!(combo.steps.get(step), Some(Move::Press { .. }));
            return self.is_over(k, step + usize::from(is_pressed) >= combo.steps.len())
        };
        let goes_on = |me: &mut Self| { me.state.on = Some((k, step + 1, now, false)); true };
        match what {
            Move::Wait(long) => if now >= since + (long * A_SECOND) as u32 { goes_on(self) } else { false },
            Move::After { player, slot } => if called(*player, slot, self.state.began).is_some() { goes_on(self) } else if now > since + WAITED { self.is_over(k, false) } else { false },
            Move::Go => { self.state.loose = true; goes_on(self) }
            Move::Use => {
                if self.is_elsewhere(me.at) { tell(self.player, "cast Use".into()); self.state.loose = true; return goes_on(self) }
                match usable(self.player, me.at) {
                    Some((tag, _)) => { if now % 8 == 0 { give(me.tag, INTERACTS, Target::Unit(tag)) } true }
                    None => if now > since + WAITED { self.is_over(k, false) } else { false },
                }
            }
            Move::Near { far, of } => {
                let Some(one) = (if *of == 0 { Some(prey) } else { alive(*of) }) else { return goes_on(self) };
                if away(one.at, me.at) <= *far || now > since + WALKED { return goes_on(self) }
                self.walk(me, one.at, false);
                true
            }
            Move::Held => if held(prey.tag) > 0.1 { goes_on(self) } else if now > since + PATIENCE { self.is_over(k, false) } else { false },
            Move::Hit => match self.state.struck { Some(true) => goes_on(self), Some(false) => self.is_over(k, false), None => if now > since + PATIENCE * 2 { self.is_over(k, false) } else { false } },
            // the order was given in the loop before and he does not cast any more
            Move::Press { slot, .. } if given => { if now <= since + 1 { self.at_once(slot, since) } goes_on(self) }
            // what he has put there a moment ago may not stand yet
            Move::Press { at: 'o', .. } if self.other(&prey).is_none() => if now > since + SAID * 2 { goes_on(self) } else { false },
            Move::Press { slot, at, away: thrown } => {
                match self.press(me, &prey, slot, *at, *thrown, combo.aim) {
                    Pressed::Given => { self.state.on = Some((k, step, now, true)); true }
                    pressed if now > since + if pressed == Pressed::Draws { DRAWS } else if self.habit.once.is_some() { TRIED * 2 } else { TRIED } => { self.lets_down(); goes_on(self) }
                    // who draws walks on
                    _ => false,
                }
            }
        }
    }
    /// What strikes at once is over before anybody sees it as his order, and its cooldown may begin only when its work is done (Tyrael's Sanctification:
    /// 3 s later): the order that was accepted is the use. The cooldown that begins later is the same one.
    unsafe fn at_once(&self, slot: &str, since: u32) {
        let (now, player) = (super::super::super::LOOP, self.player);
        let Some(eye) = (*std::ptr::addr_of_mut!(EYES)).iter_mut().find(|e| e.player == player && e.slot == slot) else { return };
        let calls: &mut Vec<Call> = &mut *std::ptr::addr_of_mut!(CALLS);
        if calls.iter().any(|c| c.player == player && c.slot == slot && c.at >= since) { return }
        eye.counted = now + WAITED;
        calls.push(Call { player, slot: slot.to_owned(), at: now, sure: true });
        tell(player, format!("used {slot}"));
    }
    /// Whether the button a combo begins with is one for this moment.
    unsafe fn could(&self, me: &Body, prey: &Body, first: Option<&Move>) -> bool {
        let Some(Move::Press { slot, at: 'p' | 'u', .. }) = first else { return true };
        red(self.player) == red(there(prey.tag).map_or(0, |u| r8(u + 0x44))) || button(me.tag, slot).is_none_or(|(ability, ..)| suits(me, prey, &ability))
    }
    unsafe fn is_over(&mut self, k: usize, whole: bool) -> bool {
        let every = self.habit.combos[k].every * A_SECOND;
        // not on the beat: between 0.8 and 1.2 of it
        let next = super::super::super::LOOP + (every * (0.8 + 0.4 * chance(self.player, 2))) as u32;
        self.state.next[k] = if k == 0 && self.habit.once.is_some() { u32::MAX } else { next };
        self.state.loose |= k == 0;
        self.state.on = None;
        self.lets_down();
        // what he does after the one combo that counts is his own
        if k == 0 || self.habit.once.is_none() { tell(self.player, if whole { "combo".into() } else { "broken".into() }) }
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
    /// He has not walked here: no hero makes so many cells in a loop.
    fn is_elsewhere(&mut self, at: [f32; 2]) -> bool {
        let is = self.state.was.is_some_and(|was| away(was, at) > 4.0);
        self.state.was = if is { None } else { Some(at) };
        is
    }
    /// The middle of the enemy heroes who stand closest together, near to the prey.
    unsafe fn most(&self, prey: &Body) -> [f32; 2] {
        let all: Vec<[f32; 2]> = (1..=10u8).filter(|p| red(*p) != red(self.player)).filter_map(|p| alive(p)).map(|one| one.at).filter(|at| away(*at, prey.at) < NEAR).collect();
        let group = |of: &[f32; 2]| { let some: Vec<&[f32; 2]> = all.iter().filter(|at| away(**at, *of) < BESIDE).collect(); let n = some.len().max(1) as f32; (some.len(), [some.iter().map(|at| at[0]).sum::<f32>() / n, some.iter().map(|at| at[1]).sum::<f32>() / n]) };
        all.iter().map(group).max_by_key(|one| one.0).map_or(prey.at, |one| one.1)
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
        let ally = match of_player(at) { Some(p) => match alive(p) { Some(one) => Some(one), None => return Pressed::No }, None => None };
        let prey = ally.as_ref().unwrap_or(prey);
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
            ('m', ..) => self.most(prey),
            _ if ally.is_some() => prey.at,
            _ => [prey.at[0] + go[0] * long * aim / 100.0 + beside[0] * off, prey.at[1] + go[1] * long * aim / 100.0 + beside[1] * off],
        };
        let toward = |k: f32| { let d = far.max(0.1); [to[0] + (me.at[0] - prey.at[0]) / d * k, to[1] + (me.at[1] - prey.at[1]) / d * k] };
        let mut targets = match at { _ if ally.is_some() => vec![Target::Unit(prey.tag), Target::Point(to)], 'm' => vec![Target::Point(to), Target::None, Target::Unit(prey.tag)], 'b' | 'o' => vec![Target::Point(to)], 'u' => vec![Target::Unit(prey.tag)], 's' => vec![Target::None, Target::Unit(me.tag), Target::Point(me.at)], _ => vec![Target::Point(to), Target::Unit(prey.tag), Target::None, Target::Unit(me.tag)] };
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
            if !matches!(at, 's' | 'b') && ally.is_none() {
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
        let (_, Some(of), apart, _) = self.ways() else { return false };
        let Some(prey) = prey_of(self.player, of, me.at) else { return false };
        let cell = &(me.tag as u64) as *const u64 as u64;
        let Some(k) = weapon_of(me.tag) else { return false };
        if gap(me, &prey) > me.reach + 0.1 || gap(me, &prey) < apart { return false }
        let seconds = |what: u32| native(what, &[cell, k]) as i32 as f32 / 4096.0 / A_SECOND;
        let (period, left) = (seconds(PERIOD), seconds(PERIOD_LEFT));
        let weapon = string(passing(native(WEAPON_IS, &[cell, k]) as u64) as u32);
        let swings = number(&field(WEAPONS_OF, &weapon, "DamagePoint"));
        if left > 2.0 / A_SECOND && !(left > 0.0 && period - left < swings + 1.0 / A_SECOND) { return false }
        self.state.said = (0, me.at);
        if target_of(me.tag) != prey.tag || does(me.tag) != "attack" { give(me.tag, "attack", Target::Unit(prey.tag)) }
        true
    }
    unsafe fn goes(&mut self, me: &Body) -> Option<[f32; 2]> {
        let now = super::super::super::LOOP;
        let player = self.player;
        let moves = self.ways().0.clone();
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
            Moves::Flee(of, far) => prey_of(player, *of, me.at).filter(|prey| away(prey.at, me.at) < *far).and_then(|prey| self.away_from(me, &prey)),
            Moves::Guard { whom, from, far } => {
                let (one, enemy) = (alive(*whom)?, prey_of(player, *from, me.at)?);
                let d = away(one.at, enemy.at).max(0.1);
                Some([one.at[0] + (enemy.at[0] - one.at[0]) / d * far, one.at[1] + (enemy.at[1] - one.at[1]) / d * far])
            }
            Moves::Strafe(of) => { let prey = prey_of(player, *of, me.at)?; self.across(me, &prey) }
            Moves::Keep { of, near, far } => {
                let prey = prey_of(player, *of, me.at)?;
                let is = away(prey.at, me.at);
                if is < *near { self.state.to = None; self.away_from(me, &prey) } else if is > *far { self.state.to = None; Some(prey.at) } else { self.across(me, &prey) }
            }
        }
    }
    /// Away from him; at the edge of where he may be he runs along it, to the side that is further from who is after him, and does not stop there.
    unsafe fn away_from(&self, me: &Body, prey: &Body) -> Option<[f32; 2]> {
        let to = back(me, prey)?;
        let Some([x, y, r]) = self.habit.leash.filter(|[x, y, r]| away(to, [*x, *y]) > *r) else { return Some(to) };
        let out = [me.at[0] - x, me.at[1] - y];
        let far = long(out[0], out[1]).max(0.1);
        let along = |side: f32| {
            let way = [out[0] / far * r - out[1] / far * side, out[1] / far * r + out[0] / far * side];
            let whole = long(way[0], way[1]);
            [x + way[0] / whole * r, y + way[1] / whole * r]
        };
        let mut sides = [along(5.0), along(-5.0)];
        sides.sort_by(|a, b| away(*b, prey.at).total_cmp(&away(*a, prey.at)));
        sides.into_iter().find(|at| native(PASSABLE, &[point(*at)]) as u8 != 0).or(Some(to))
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
unsafe fn button(tag: u32, slot: &str) -> Option<(String, u8, u64)> { lies(tag, slot, &[HIDDEN, DISABLED]) }
/// The button of a slot of his hero is ready in `left` seconds and has so many charges; less than 0: as it is. Of two buttons on one slot (the heroic
/// abilities) it is the one the game shows.
pub unsafe fn set_slot(player: u8, slot: &str, left: f32, charges: i32) -> Result<(), String> {
    let tag = fighter(player).filter(|tag| there(*tag).is_ok()).ok_or_else(|| format!("player {player} has no hero there"))?;
    let (ability, _, what) = lies(tag, slot, &[HIDDEN]).ok_or_else(|| format!("the hero of player {player} has no button {slot} now"))?;
    // whoever waits for this button (`calls`) is not to take it for a press
    (*std::ptr::addr_of_mut!(EYES)).retain(|eye| eye.player != player || eye.slot != slot);
    let cost = |name: &str| field(ABILITIES, &ability, &format!("Cost[0].{name}"));
    if charges >= 0 {
        let cell = &(tag as u64) as *const u64 as u64;
        let most = native(CHARGES, &[cell, what, 0]) as i32 / 4096;
        if most <= 0 { return Err(format!("{slot}: {ability} has no charges")) }
        let used = (most - charges).max(0) as f32;
        // the next one comes as it does after a use
        conditions::charge(tag, &cost("Charge.Link"), used, if used > 0.0 { number(&cost("Charge.TimeUse")) } else { 0.0 })?;
    }
    if left >= 0.0 {
        let link = cost("Cooldown.Link");
        if link.is_empty() { return Err(format!("{slot}: {ability} has no cooldown")) }
        conditions::cooldown(tag, &link, left)?;
    }
    Ok(())
}
unsafe fn lies(tag: u32, slot: &str, barred: &[u64]) -> Option<(String, u8, u64)> {
    let cell = &(tag as u64) as *const u64 as u64;
    let kind = string(passing(native(UNIT_TYPE, &[cell]) as u64) as u32);
    let list = "CardLayouts[0].LayoutButtons";
    for k in 0..native(COUNT, &[UNITS, text(&kind), text(list), ANY]) {
        let of = |name: &str| field(UNITS, &kind, &format!("{list}[{k}].{name}"));
        if of("Slot") != slot { continue }
        let Some((ability, index)) = command(&of("AbilCmd")) else { continue };
        let what = passing(native(ABILITY, &[text(&ability), index as u64]) as u64);
        if what == 0 || barred.iter().any(|s| native(COMMAND_STATE, &[cell, what, *s]) as u8 != 0) { continue }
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
        (what != 0 && !barred.iter().any(|s| native(COMMAND_STATE, &[cell, what, *s]) as u8 != 0)).then_some((ability, 0, what))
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
        let habit = super::read("flee 6 6.5; attack 6 2.5; cast 1 6 90 11.5-13 Ability1").unwrap();
        assert_eq!(habit.moves, super::Moves::Flee(6, 6.5));
        assert_eq!((habit.attack, habit.apart, habit.combos[0].least, habit.combos[0].range), (Some(6), 2.5, 11.5, 13.0));
        let habit = super::read("keep 1 6 9; attack 1; if weak 0 30 hold flee 1 12; if near 1 4.5 cast chase 1 & attack 1 1.5").unwrap();
        assert_eq!(habit.rules[0], super::Rule { when: super::Sees::Weak(0, 30.0), casts: false, moves: super::Moves::Flee(1, 12.0), attack: None, apart: f32::MIN });
        assert_eq!((habit.rules[1].when, habit.rules[1].casts, habit.rules[1].attack, habit.rules[1].apart), (super::Sees::Near(1, 4.5), true, Some(1), 1.5));
        assert!(super::read("if weak 0 30 hold").is_err() && super::read("if weak 0 30 hold cast 1 6 90 10 Ability1").is_err() && super::read("if tall 0 30 hold stand").is_err());
        assert!(super::read("jump 3").is_err() && super::read("wander 1 2").is_err() && super::read("cast 1 5 50 9").is_err() && super::read("keep 11 1 2").is_err());
        let habit = super::read("chase 0; attack 0; once 2; cast 0 9 100 99 near6@2 use after3.Heroic wait0.5 Heroic@2 Ability1@most go; judge 1.5").unwrap();
        assert_eq!((habit.once, habit.judge), (Some(2.0), Some(1.5)));
        assert_eq!(habit.combos[0].steps[..2], [super::Move::Near { far: 6.0, of: 2 }, super::Move::Use]);
        assert!(matches!(&habit.combos[0].steps[4], super::Move::Press { at: 'B', .. }) && super::of_player('B') == Some(2) && super::of_player('m').is_none());
        assert!(super::read("cast 0 9 100 99 after3").is_err() && super::read("cast 0 9 100 99 Heroic@11").is_err());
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
