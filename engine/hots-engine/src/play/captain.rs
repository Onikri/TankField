//! Which way a side of our level plays the map: who holds which lane and how, which camp is taken and when, whom to gank from where, and when to
//! come together. The hands (hands.rs) fight; as long as nobody is there to be fought they go by the job the captain has given.
//!
//! The rules are those players of the high leagues write down (docs/handover/animations-scenarios.md names the sources), and each of them stayed
//! only when whole matches against the game's best level went better with it (tools/aifight):
//! - a fight that is on is joined by those who can be there soon, when that makes us one more than they are; the tank goes first, the others stay
//!   behind him; two more of them than of ours, or a talent tier behind, and those in it come out;
//! - one of theirs who has come too far forward alone is ganked by two at least, from the bush at his side, on his way home;
//! - a lane is frozen (`Style::Freeze`) when one of theirs stands against us alone and a second one of ours is near enough to gank him: their minions
//!   stay a few more than ours, just out of our towers' reach, and whoever wants them has to come far forward;
//! - a lane is pushed when nobody of theirs can come; for the rest the lanes are the business of the game's own tree;
//! - a camp is begun after a fight that was won, with the fewest who can do it, the own ones first; theirs when they cannot come;
//! - whom one has not seen for some seconds may be anywhere.
//!
//! It knows of theirs only what its side sees, and what stands on everybody's screen: levels, who is dead, which camps are up.
//!
//! The engine gives every hero that thinks a goal of its own, and its think tree carries it out (the nodes GoalDoLane, GoalGank... read it). What
//! belongs to the battlefield itself (a tribute, a shrine, a vehicle, the regeneration at a well) stays with it. It lies in the hero's mind:
//! r64(unit + 0x218) + 0xb0, as 0x1d4d7f0 (a gank), 0x1d51690 (a camp) and 0x1d4af10 (a lane) write it: +0 the goal's own link, +8 the kind,
//! +0xc the place, +0x14 the unit it is about, +0x18 how wide, +0x1c where it is safe, +0x24 the threat there.
use super::*;
#[path = "brain/team.rs"] mod team;
pub(super) use team::{withdraw, can_advance, target, waiting};

const CREATURES: u32 = 8; const WELL: u32 = 3; const ALTAR: u32 = 4; const INTERACT: u32 = 5; const BEACON: u32 = 9; const ATTACK: u32 = 10; const ESCORT: u32 = 11; const COLLECT: u32 = 12;
#[derive(Clone, Copy, Debug)]
pub struct Goal { pub kind: u32, pub at: [f32; 2], pub unit: u32, pub wide: f32, pub safe: [f32; 2], pub threat: f32 }
unsafe fn goal_cell(u: u64) -> Option<u64> { let mind = r64(u + 0x218); (mind != 0).then_some(mind + 0xb0) }
unsafe fn goal(u: u64) -> Option<Goal> {
    let c = goal_cell(u)?;
    let real = |at: u64| r32(at) as i32 as f32 / 4096.0;
    Some(Goal { kind: r32(c + 8), at: [real(c + 0xc), real(c + 0x10)], unit: r32(c + 0x14), wide: real(c + 0x18), safe: [real(c + 0x1c), real(c + 0x20)], threat: real(c + 0x24) })
}

// ---- the map
/// The lanes' points, from the blue core to the red one: what the script's AILaneWaypointAdd has filled (0x3b760c8, 0xf0 a lane, +8 how many).
const LANES: u64 = 0x3b760c8; const LANE_POINT: u32 = 0x1cfd930; // lane from 1, point from 1, offset
static mut WAYS_OF: Option<Vec<Vec<[f32; 2]>>> = None;
unsafe fn lanes() -> &'static [Vec<[f32; 2]>] {
    let all: &'static mut Option<Vec<Vec<[f32; 2]>>> = &mut *std::ptr::addr_of_mut!(WAYS_OF);
    if all.as_ref().is_none_or(|a| a.is_empty() && super::super::super::LOOP % 160 == 0) {
        let (table, count) = (r64(img(LANES)), r32(img(LANES + 8)).min(8));
        let real = |x: u32| x as i32 as f32 / 4096.0;
        *all = Some((0..count as u64).filter(|_| table != 0).map(|k| (1..=r32(table + 0xf0 * k + 8).min(60) as u64).map(|n| {
            let place = passing(native(LANE_POINT, &[k + 1, n, 0]) as u64);
            [POINT_X, POINT_Y].map(|f| real(native(f, &[place])))
        }).collect::<Vec<_>>()).filter(|l| l.len() > 1).collect());
    }
    all.as_deref().unwrap_or(&[])
}
fn long(lane: &[[f32; 2]]) -> f32 { lane.windows(2).map(|w| away(w[0], w[1])).sum() }
/// How far along a lane the nearest point of it to a place is, and how far off it.
fn along(lane: &[[f32; 2]], at: [f32; 2]) -> (f32, f32) {
    let (mut best, mut gone) = ((0.0, f32::MAX), 0.0);
    for w in lane.windows(2) {
        let (way, size) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], away(w[0], w[1]).max(0.01));
        let part = (((at[0] - w[0][0]) * way[0] + (at[1] - w[0][1]) * way[1]) / size / size).clamp(0.0, 1.0);
        let off = away(at, [w[0][0] + way[0] * part, w[0][1] + way[1] * part]);
        if off < best.1 { best = (gone + size * part, off) }
        gone += size;
    }
    best
}
fn place_at(lane: &[[f32; 2]], mut far: f32) -> [f32; 2] {
    for w in lane.windows(2) {
        let size = away(w[0], w[1]).max(0.01);
        if far <= size { let part = (far / size).max(0.0); return [w[0][0] + (w[1][0] - w[0][0]) * part, w[0][1] + (w[1][1] - w[0][1]) * part] }
        far -= size;
    }
    *lane.last().unwrap()
}
/// The bushes: a bit a cell, 256 x 256, as 0x9b0780 sets them and 0x9b0e60 asks for them.
const BUSHES: u64 = 0x2f3d630;
unsafe fn is_bush(at: [f32; 2]) -> bool {
    let (x, y) = (at[0] as i32, at[1] as i32);
    (0..256).contains(&x) && (0..256).contains(&y) && r32(img(BUSHES) + 0x30030 + 4 * ((x >> 5) + y * 8) as u64) >> (x & 31) & 1 != 0
}
/// The bush nearest to a place that none of theirs looks into.
unsafe fn bush(near: [f32; 2], far: f32, foes: &[[f32; 2]]) -> Option<[f32; 2]> {
    let (n, mut best) = (far as i32, None::<(f32, [f32; 2])>);
    for dx in -n..=n { for dy in -n..=n {
        let at = [(near[0] as i32 + dx) as f32 + 0.5, (near[1] as i32 + dy) as f32 + 0.5];
        let off = away(at, near);
        if off < far && best.is_none_or(|b| off < b.0) && is_bush(at) && foes.iter().all(|f| away(*f, at) > 6.0) && native(PASSABLE, &[point(at)]) as u8 != 0 { best = Some((off, at)) }
    } }
    best.map(|b| b.1)
}

// ---- what a side knows and does
#[derive(Clone, Copy)] struct Sight { when: u32, at: [f32; 2], part: f32 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    /// The lane, and how it is played.
    Lane(u8, Style),
    /// The place of the flag.
    Camp([f32; 2]),
    /// The player it is about, and where one waits for him first.
    Gank(u8, [f32; 2]),
    /// Where the side comes together, and where the enemy is.
    Join([f32; 2], [f32; 2]),
    Back([f32; 2]),
    /// Goes with this one of ours.
    With(u8),
    /// Rally on our side of a public objective, then let its tree handle interaction.
    Stage([f32; 2], [f32; 2]),
    /// The anchor: what is being taken, and where he stands before it (book.rs).
    Guard([f32; 2], [f32; 2]),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Style { Freeze, Clear, Push,
    /// Nobody of ours was at this wave: its experience, and the wall behind it.
    Cover }
#[derive(Clone, Copy)] struct Job { what: Do, since: u32 }
#[derive(Clone, Default)]
pub struct Memory {
    seen: [Option<Sight>; 11],
    jobs: [Option<Job>; 11],
    teams: [team::Team; 2],
}
static mut MEMORY: Memory = Memory { seen: [None; 11], jobs: [None; 11], teams: [team::Team::EMPTY; 2] };
pub unsafe fn forget() { (WAYS_OF, DEEDS) = (None, None); MEMORY = Memory::default() }
pub unsafe fn keep() -> Memory { (*std::ptr::addr_of!(MEMORY)).clone() }
pub unsafe fn put_back(were: Memory) { MEMORY = were }

const LEVEL: u32 = 0x2053b60; // &unit (UnitLevel)
const DAMAGE: u32 = 0x205b830; // &unit, from 1, attribute, the most (UnitWeaponDamage)
pub(super) unsafe fn level(tag: u32) -> i32 { native(LEVEL, &[&(tag as u64) as *const u64 as u64]) as i32 }
/// The talent tiers of the game.
fn tier(level: i32) -> usize { [4, 7, 10, 13, 16, 20].iter().filter(|t| level >= **t).count() }
/// What its weapon does in a second.
pub(super) unsafe fn hurts(tag: u32) -> f32 {
    let cell = &(tag as u64) as *const u64 as u64;
    if native(WEAPONS, &[cell]) == 0 { return 0.0 }
    native(DAMAGE, &[cell, 1, 0, 0]) as i32 as f32 / 4096.0 / period(cell).max(0.1)
}
/// What a hero is made for, out of the data (CHero.ExpandedRole).
#[derive(Clone, Copy, PartialEq, Debug)] enum Role { Tank, Bruiser, Blade, Shooter, Healer, Other }
static mut DEEDS: Option<HashMap<String, Role>> = None;
unsafe fn role(tag: u32) -> Role {
    let name = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
    let all: &'static mut Option<HashMap<String, Role>> = &mut *std::ptr::addr_of_mut!(DEEDS);
    *all.get_or_insert_with(HashMap::new).entry(name).or_insert_with_key(|name| match field(HEROES, name.strip_prefix("Hero").unwrap_or(name), "ExpandedRole").as_str() {
        "Tank" => Role::Tank, "Bruiser" => Role::Bruiser, "MeleeAssassin" => Role::Blade, "RangedAssassin" => Role::Shooter, "Healer" => Role::Healer, _ => Role::Other,
    })
}
pub(super) unsafe fn is_tank(tag: u32) -> bool { role(tag) == Role::Tank }
struct Man { player: u8, tag: u32, at: [f32; 2], part: f32, life: f32, reach: f32, radius: f32, hurts: f32, role: Role, busy: bool }
/// A lane as a side sees it: `t` grows from its own core to theirs.
struct Front { wall: f32, their_wall: f32, long: f32, ours: f32, theirs: f32, our_front: Option<f32>, their_front: Option<f32>, /* won at a camp: ours, theirs */ hired: [bool; 2] }
struct Camp { at: [f32; 2], guards: Vec<u32>, life: f32, hurts: f32, taken: bool, own: f32 }

/// So long what was seen is taken for true, in loops.
const FRESH: u32 = 10 * 16;
const EVERY: u32 = 8;
/// Minions this near to each other belong to one wave.
const WAVE: f32 = 9.0;

fn on_the_way(lane: &[[f32; 2]], side: bool, at: [f32; 2]) -> f32 { let s = along(lane, at).0; if side { long(lane) - s } else { s } }
fn on_the_lane(lane: &[[f32; 2]], side: bool, t: f32) -> [f32; 2] { place_at(lane, if side { long(lane) - t } else { t }) }
fn front(lane: &[[f32; 2]], all: &[Vec<[f32; 2]>], side: bool, sky: &Sky) -> Front {
    let far = long(lane);
    let mine = |at: [f32; 2]| { let off = along(lane, at).1; off < 9.0 && all.iter().all(|l| along(l, at).1 >= off - 0.01) };
    let t = |at: [f32; 2]| on_the_way(lane, side, at);
    let (mut f, mut walls) = (Front { wall: 0.0, their_wall: far, long: far, ours: 0.0, theirs: 0.0, our_front: None, their_front: None, hired: [false; 2] }, [0.0f32, far]);
    for w in sky.towers.iter().filter(|w| mine(w.1)) { let t = t(w.1); if w.0 == side { if t < far * 0.6 { walls[0] = walls[0].max(t) } } else if t > far * 0.4 { walls[1] = walls[1].min(t) } }
    (f.wall, f.their_wall) = (walls[0], walls[1]);
    let creeps: Vec<(bool, f32, f32)> = sky.creeps.iter().filter(|c| mine(c.at)).map(|c| (c.red == side, t(c.at), c.life)).collect();
    for c in sky.creeps.iter().filter(|c| c.hired && mine(c.at)) { f.hired[(c.red != side) as usize] = true }
    f.our_front = creeps.iter().filter(|c| c.0).map(|c| c.1).max_by(|a, b| a.total_cmp(b));
    f.their_front = creeps.iter().filter(|c| !c.0).map(|c| c.1).min_by(|a, b| a.total_cmp(b));
    if let Some(at) = f.their_front.or(f.our_front) {
        f.ours = creeps.iter().filter(|c| c.0 && (c.1 - at).abs() < WAVE).map(|c| c.2).sum();
        f.theirs = creeps.iter().filter(|c| !c.0 && (c.1 - at).abs() < WAVE).map(|c| c.2).sum();
    }
    f
}
impl Front {
    /// Where the waves meet, or will.
    fn at(&self) -> f32 { match (self.our_front, self.their_front) { (Some(a), Some(b)) => (a + b) / 2.0, (None, Some(b)) => b, (Some(a), None) => a, _ => self.long / 2.0 }.clamp(self.wall, self.their_wall) }
}

/// Before the hands of a side's heroes move: once in half a second the jobs are looked over. `led`: those who are on our level.
pub unsafe fn plan(led: &[u8], sky: &Sky, views: &[Option<Sky>; 2]) {
    let now = super::super::super::LOOP;
    if now % 4 != 0 { return }
    for side in [false, true] {
        let led: Vec<u8> = led.iter().copied().filter(|p| red(*p) == Some(side)).collect();
        if led.is_empty() { continue }
        let view = views[side as usize].as_ref().unwrap_or(sky);
        if numbers(side).shared() {
            let memory = &mut *std::ptr::addr_of_mut!(MEMORY);
            memory.teams[side as usize].observe(side, led[0], view, now);
        }
        if now % EVERY == 0 && !lanes().is_empty() { plan_side(side, &led, view, now) }
    }
}
unsafe fn men(side: bool, led: &[u8], sky: &Sky) -> Vec<Man> {
    let n = numbers(side);
    (1..=10u8).filter(|p| red(*p) == Some(side)).filter_map(|player| {
        let tag = fighter(player)?;
        let u = there(tag).ok()?;
        if !in_play(u) || native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 == 0 { return None }
        let b = body(tag);
        // the battlefield's own business, a well, the way home
        let at_it = goal(u).is_some_and(|g| match g.kind { WELL | ALTAR | INTERACT | ATTACK | ESCORT => true, COLLECT => away(g.at, b.at) < n.gathers, CREATURES => n.errands > 0.0 && !sky.flags.iter().any(|f| away(f.1, g.at) < 12.0), BEACON => !is_a_tower(g.unit), _ => false });
        Some(Man { player, tag, at: b.at, part: b.part, life: b.life, reach: b.reach, radius: b.radius, hurts: hurts(tag), role: role(tag), busy: at_it || has(tag, RESTS) || !led.contains(&player) })
    }).collect()
}
/// A watch tower is worth a walk, but not five.
unsafe fn is_a_tower(tag: u32) -> bool { string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32).contains("WatchTower") }
unsafe fn camps(side: bool, sky: &Sky, homes: [[f32; 2]; 2]) -> Vec<Camp> {
    // the sign over a flag comes only when somebody has it
    let has = |at: [f32; 2]| sky.flags.iter().any(|f| f.0.is_some() && away(f.1, at) < 3.0);
    sky.flags.iter().filter(|f| f.0.is_none()).map(|f| {
        let guards: Vec<&Creep> = sky.guards.iter().filter(|g| away(g.at, f.1) < 11.0).collect();
        Camp { at: f.1, life: guards.iter().map(|g| g.life).sum(), hurts: guards.iter().map(|g| hurts(g.tag)).sum(), guards: guards.iter().map(|g| g.tag).collect(), taken: has(f.1), own: away(f.1, homes[side as usize]) / (away(f.1, homes[0]) + away(f.1, homes[1])).max(1.0) }
    }).collect()
}
/// How many of the others live and were not seen for five seconds, as this side's captain knows it (`plan_side`).
pub(super) unsafe fn unseen(side: bool) -> usize {
    let (memory, now) = (&*std::ptr::addr_of!(MEMORY), super::super::super::LOOP);
    (1..=10u8).filter(|p| red(*p) == Some(!side)).filter(|p| {
        let lives = fighter(*p).is_some_and(|tag| there(tag).is_ok() && native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 != 0);
        lives && !memory.seen[*p as usize].is_some_and(|s| now.saturating_sub(s.when) < 80)
    }).count()
}
/// Who of the men takes which of the open lanes so that all together are worth the most; `left` lanes are to be taken.
fn share(k: usize, open: &[usize], left: usize, taken: &mut Vec<Option<usize>>, men: usize, worth: &dyn Fn(usize, usize) -> f32, sum: f32, best: &mut (f32, Vec<Option<usize>>)) {
    if left == 0 || k == open.len() { if left == 0 && sum > best.0 { *best = (sum, taken.clone()) } return }
    for m in (0..men).filter(|m| !taken.contains(&Some(*m))).collect::<Vec<_>>() {
        taken.push(Some(m)); share(k + 1, open, left - 1, taken, men, worth, sum + worth(m, open[k]), best); taken.pop();
    }
    if open.len() - k > left { taken.push(None); share(k + 1, open, left, taken, men, worth, sum, best); taken.pop(); }
}
unsafe fn plan_side(side: bool, led: &[u8], sky: &Sky, now: u32) {
    let memory: &mut Memory = &mut *std::ptr::addr_of_mut!(MEMORY);
    let ways = lanes();
    let homes = [home(1), home(6)];
    // what is known of theirs
    let (mut alive, mut their_tier) = (0, 0);
    for p in (1..=10u8).filter(|p| red(*p) == Some(!side)) {
        let Some(tag) = fighter(p) else { memory.seen[p as usize] = None; continue };
        let stands = there(tag).is_ok() && native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 != 0;
        if !stands { memory.seen[p as usize] = None; continue }
        alive += 1;
        their_tier = their_tier.max(tier(level(tag)));
    }
    for b in heroes(Some(led[0]), !side, [0.0; 2], 9999.0) {
        if let Some(p) = (1..=10u8).find(|p| fighter(*p) == Some(b.tag)) { memory.seen[p as usize] = Some(Sight { when: now, at: b.at, part: b.part }) }
    }
    let seen: Vec<(u8, Sight)> = (1..=10u8).filter(|p| red(*p) == Some(!side)).filter_map(|p| Some((p, memory.seen[p as usize]?))).filter(|s| now - s.1.when < FRESH).collect();
    let unseen = alive - seen.iter().filter(|s| now - s.1.when < 80).count().min(alive);
    let ours = men(side, led, sky);
    let our_tier = ours.iter().map(|m| tier(level(m.tag))).max().unwrap_or(0);
    let mut jobs: [Option<Do>; 11] = [None; 11];
    let fronts: Vec<Front> = ways.iter().map(|l| front(l, ways, side, sky)).collect();
    let n = numbers(side);
    let team = &mut memory.teams[side as usize];
    let mut free: Vec<&Man> = ours.iter().filter(|m| !m.busy && !team.leaving(m.player)).collect();
    let without = n.without as u32; // for comparisons only
    let near = |at: [f32; 2], far: f32| seen.iter().filter(|s| away(s.1.at, at) < far).count();
    let fit = |m: &Man| m.part > 0.5 && !team.leaving(m.player);
    let was = |p: u8| memory.jobs[p as usize];
    // who stands before a wall that is being broken is not called away from it
    let holds = |m: &Man| match was(m.player) { Some(Job { what: Do::Lane(k, _), .. }) => fronts.get(k as usize).is_some_and(|f| f.their_front.is_some_and(|t| t < f.wall + if f.hired[1] { 16.0 } else { 4.0 }) && ours.iter().filter(|o| away(o.at, on_the_lane(&ways[k as usize], side, f.wall)) < 20.0).count() < 2), _ => false };

    // ---- a fight that is on: who can be there soon goes, when that makes us as many as they are; else those in it come out
    if let Some(spot) = ours.iter().filter(|m| without & 8 == 0 && !team.leaving(m.player) && near(m.at, 11.0) > 0).max_by_key(|m| ours.iter().filter(|o| away(o.at, m.at) < 12.0).count() * 10 + near(m.at, 12.0)) {
        let theirs = near(spot.at, 15.0);
        let there = ours.iter().filter(|o| !team.leaving(o.player) && away(o.at, spot.at) < 13.0).count();
        let mut come: Vec<&&Man> = free.iter().filter(|m| away(m.at, spot.at) >= 13.0 && fit(m) && !holds(m)).collect();
        come.sort_by(|a, b| away(a.at, spot.at).total_cmp(&away(b.at, spot.at)));
        // one who holds a lane alone comes only when he is needed and the way is short
        let soon: Vec<u8> = come.iter().filter(|m| away(m.at, spot.at) < if matches!(was(m.player), Some(Job { what: Do::Lane(..), .. })) { if n.soaks > 0.0 && our_tier < 3 { 13.0 } else { 22.0 } } else { 38.0 }).map(|m| m.player).collect();
        let foe = seen.iter().map(|s| s.1.at).min_by(|a, b| away(*a, spot.at).total_cmp(&away(*b, spot.at))).unwrap_or(spot.at);
        // a talent tier behind counts as one of us less
        let need = theirs + (our_tier < their_tier) as usize - (n.tier_up > 0.0 && our_tier > their_tier && theirs > 1) as usize;
        let hurt = seen.iter().any(|s| s.1.part < 0.45 && away(s.1.at, spot.at) < 12.0);
        // even numbers are taken on with the weighty abilities ready, not with all of them spent
        let (all, ready) = ours.iter().filter(|o| away(o.at, spot.at) < 13.0 || soon.contains(&o.player)).map(|o| weighty(o.tag)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let need = need + (without & 32 == 0 && all >= 3 && ready * 3 < all && !hurt) as usize;
        let red = super::book::red_light(side, spot.at, (our_tier, their_tier), sky);
        let need = (need as i32 + red).max(1) as usize;
        if there + soon.len() >= need && theirs > 0 && !(there == 1 && theirs == 1 && !hurt) {
            // one more than they are, not all there are
            let come = (need + 1).saturating_sub(there);
            for m in free.iter().filter(|m| away(m.at, spot.at) < 13.0 || soon.iter().take(come).any(|p| *p == m.player)) { jobs[m.player as usize] = Some(Do::Join(spot.at, foe)) }
        } else if theirs as i32 + red > there as i32 + 1 {
            // two more than we are; one more alone does not drive a hero off his lane
            for m in free.iter().filter(|m| away(m.at, spot.at) < 13.0 && near(m.at, 10.0) > 0) { jobs[m.player as usize] = Some(Do::Back(home(m.player))) }
        }
    }
    free.retain(|m| jobs[m.player as usize].is_none());

    // ---- one of theirs alone and far from home: two of ours take him, from the bush at his side
    let prey = seen.iter().filter(|s| now - s.1.when < 48).filter(|s| seen.iter().all(|o| o.0 == s.0 || away(o.1.at, s.1.at) > 17.0)).filter_map(|s| {
        let (lane, off) = ways.iter().enumerate().map(|(k, l)| (k, along(l, s.1.at).1)).min_by(|a, b| a.1.total_cmp(&b.1))?;
        let deep = fronts[lane].their_wall - on_the_way(&ways[lane], side, s.1.at);
        if deep < 12.0 || off > 20.0 { return None }
        let mut who: Vec<&&Man> = free.iter().filter(|m| fit(m) && away(m.at, s.1.at) < 40.0 && !holds(m)).collect();
        who.sort_by(|a, b| away(a.at, s.1.at).total_cmp(&away(b.at, s.1.at)));
        let who: Vec<u8> = who.iter().take(3).map(|m| m.player).collect();
        let strong: f32 = free.iter().filter(|m| who.contains(&m.player)).map(|m| m.hurts).sum();
        (who.len() >= 2 && strong > 0.0).then_some((deep + (1.0 - s.1.part) * 30.0, s.0, s.1.at, lane, who))
    }).max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, player, at, lane, who)) = prey.filter(|_| without & 4 == 0) {
        // on his way home
        let t = on_the_way(&ways[lane], side, at);
        let behind = on_the_lane(&ways[lane], side, t + 6.0);
        let eyes: Vec<[f32; 2]> = seen.iter().map(|s| s.1.at).collect();
        let wait = bush(behind, 12.0, &eyes).unwrap_or(behind);
        for p in who { jobs[p as usize] = Some(Do::Gank(player, wait)) }
    }
    free.retain(|m| jobs[m.player as usize].is_none());

    let dead = 5usize.saturating_sub(alive);
    let ours_dead = 5usize.saturating_sub(ours.len());
    let won = dead as f32 >= ours_dead as f32 + n.after;
    let value = |m: &Man| (n.quests > 0.0 && hungers(m.tag, "near", "minion")) as i32 * 2 + match m.role { Role::Bruiser => 5, Role::Blade => 4, Role::Shooter => 3, Role::Other => 3, Role::Tank => 1, Role::Healer => 0 }
        + if n.solo > 0.0 { super::plan(m.tag).map_or(0, |p| (n.solo * (p.alone as i32 + p.clears as i32) as f32) as i32) } else { 0 };
    // ---- every lane has its man, the best at it, and nobody changes for a trifle: experience is lost wherever a wave falls and none of ours is by
    if n.keepers > 0.0 {
        let keeps = |m: &Man, k: usize| matches!(was(m.player), Some(Job { what: Do::Lane(l, Style::Cover), .. }) if l as usize == k);
        // whom the battlefield calls from far off stays with his wave
        let called = |m: &Man| n.stays > 0.0 && led.contains(&m.player) && !has(m.tag, RESTS) && there(m.tag).ok().and_then(|u| goal(u)).is_some_and(|g| matches!(g.kind, INTERACT | BEACON | ESCORT) && away(g.at, m.at) > n.stays);
        let who: Vec<&Man> = ours.iter().filter(|m| m.role != Role::Healer && m.part > 0.35 && !team.leaving(m.player) && jobs[m.player as usize].is_none() && (free.iter().any(|f| f.player == m.player) || called(m))).collect();
        let mut open: Vec<usize> = (0..ways.len()).filter(|k| !ours.iter().any(|m| !led.contains(&m.player) && along(&ways[*k], m.at).1 < 6.0)).collect();
        // where their wave stands deepest in our half first
        open.sort_by(|a, b| (fronts[*a].at() / fronts[*a].long).total_cmp(&(fronts[*b].at() / fronts[*b].long)).then(a.cmp(b)));
        let many = open.len().min(who.len()).min(n.keepers as usize);
        let worth = |m: usize, k: usize| value(who[m]) as f32 * 5.0 + if keeps(who[m], k) { 40.0 } else { 0.0 } - away(who[m].at, on_the_lane(&ways[k], side, fronts[k].at())) * 0.5;
        let mut best = (f32::MIN, Vec::new());
        share(0, &open, many, &mut Vec::new(), who.len(), &worth, 0.0, &mut best);
        for (k, m) in best.1.iter().enumerate() { if let Some(m) = m { jobs[who[*m].player as usize] = Some(Do::Lane(open[k] as u8, Style::Cover)) } }
        free.retain(|m| jobs[m.player as usize].is_none());
    }

    // ---- a camp: the waves are pushed off, and the nearest few are enough for its guards
    if without & 2 == 0 {
        // a lane can be left for that long when their minions are not at our wall yet
        let bare = fronts.iter().filter(|f| f.their_front.is_some_and(|t| t < f.wall + 7.0)).count();
        let best = camps(side, sky, homes).into_iter().filter_map(|c| {
            let ours_already = |m: &Man| matches!(was(m.player), Some(Job { what: Do::Camp(at), .. }) if at == c.at);
            let begun = free.iter().any(|m| ours_already(m));
            let mut who: Vec<&Man> = free.iter().copied().filter(|m| !holds(m)).filter(|m| m.part > 0.25 && ours_already(m) || m.part > 0.45 && away(m.at, c.at) < 70.0).collect();
            // a healer needs an age for the guards, and the others need him
            if n.camps > 0.0 { who.retain(|m| m.role != Role::Healer) }
            who.sort_by(|a, b| { let far = |m: &Man| away(m.at, c.at) - if ours_already(m) { 60.0 } else { 0.0 } - if n.camps > 0.0 { value(m) as f32 * 7.0 } else { 0.0 }; far(a).total_cmp(&far(b)).then(a.player.cmp(&b.player)) });
            if c.guards.is_empty() { return (begun && !c.taken).then(|| (99.0, c.at, who.iter().take(1).map(|m| m.player).collect::<Vec<u8>>())) } // the flag is still to be stood on
            // theirs: only when they cannot come
            let clear = near(c.at, 32.0) == 0;
            let safe = if c.own < 0.5 { near(c.at, 20.0) == 0 } else { clear && (won || dead >= 2 || unseen == 0) };
            let slack = if begun { 1.5 } else { 1.0 };
            let least = if c.own < 0.5 { 1 } else { 3 };
            // as few as can do it
            let (mut time, mut price) = (999.0, 999.0);
            let enough = (least..=who.len().min(4)).find(|k| {
                let go = &who[..*k];
                let (strong, tough) = (go.iter().map(|m| m.hurts).sum::<f32>() * 1.6, go.iter().map(|m| m.life).sum::<f32>());
                time = c.life / strong.max(1.0);
                // the guards fall one after the other: they do half of it; a healer makes up for a third
                price = c.hurts * time / 2.0 / tough.max(1.0) * if go.iter().any(|m| m.role == Role::Healer) { 0.7 } else { 1.0 };
                time < 30.0 * slack && price < 0.5 * slack || begun && time < 7.0 // what is nearly down heals again when it is left
            });
            if says() && now % 320 == 0 { eprintln!("CAMP {now} {side} at {:.0} {:.0} own {:.2} guards {} life {:.0} hurts {:.0}; {} could, {enough:?} go: time {time:.1} price {price:.2} safe {safe} bare {bare}", c.at[0], c.at[1], c.own, c.guards.len(), c.life, c.hurts, who.len()) }
            let k = enough?;
            // every wave of theirs has somebody else of ours before it, nobody is fighting, and it goes quickly
            let calm = n.camps > 0.0 && c.own < 0.5 && k <= 2 && bare == 0 && time < n.quick && price < n.quick / 60.0 && dead >= ours_dead && jobs.iter().flatten().all(|j| !matches!(j, Do::Join(..) | Do::Back(_)))
                && (0..ways.len()).all(|l| fronts[l].their_front.is_none_or(|t| { let at = on_the_lane(&ways[l], side, t); ours.iter().any(|o| away(o.at, at) < 24.0 && !who[..k].iter().any(|m| m.player == o.player)) }));
            // the camps are up half a minute after the gates, the first objective is announced two minutes later (guide, 8.7)
            let calm = calm || n.early > 0.0 && now < 140 + 150 * 16 && c.own < 0.5 && k <= 3 && bare == 0 && time < n.early && price < 0.6 && dead >= ours_dead && jobs.iter().flatten().all(|j| !matches!(j, Do::Join(..) | Do::Back(_)))
                && (0..ways.len()).all(|l| fronts[l].their_front.is_none_or(|t| { let at = on_the_lane(&ways[l], side, t); ours.iter().any(|o| away(o.at, at) < 24.0 && !who[..k].iter().any(|m| m.player == o.player)) }));
            let walk = who[..k].iter().map(|m| away(m.at, c.at)).fold(0.0, f32::max);
            // somebody has to be left for the lanes; and it is begun only when more of them are down than of ours: taken at any time camps cost
            // more in lanes than their men bring
            if !safe || !begun && !calm && (bare > 0 && !won || free.len() < k + 1 && !won || dead <= ours_dead) { return None }
            Some((if begun { 50.0 } else { 20.0 } + (0.5 - c.own) * 10.0 + c.life / 2500.0 - time * 0.2 - walk * 0.2 - k as f32 * 3.0, c.at, who[..k].iter().map(|m| m.player).collect()))
        }).filter(|c| c.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, at, who)) = best { for p in who { jobs[p as usize] = Some(Do::Camp(at)) } }
    }
    free.retain(|m| jobs[m.player as usize].is_none());

    // ---- the tank before those who take something, on the way the others come
    if n.anchor > 0.0 {
        for m in ours.iter().filter(|m| m.role == Role::Tank && led.contains(&m.player) && m.part > 0.4 && !has(m.tag, RESTS) && !team.leaving(m.player)) {
            if matches!(jobs[m.player as usize], Some(Do::Join(..) | Do::Back(_) | Do::Gank(..))) { continue }
            let camp = jobs.iter().enumerate().find_map(|(p, j)| match j { Some(Do::Camp(at)) if p != m.player as usize => Some(*at), _ => None });
            let point = || ours.iter().filter(|o| o.player != m.player && !has(o.tag, RESTS)).filter_map(|o| { let g = goal(there(o.tag).ok()?)?; ((g.kind == INTERACT || g.kind == BEACON && !is_a_tower(g.unit)) && away(g.at, o.at) < 14.0).then_some(g.at) }).next();
            let at = camp.or_else(point); let Some(at) = at.filter(|at| away(*at, m.at) < 45.0) else { continue };
            let stand = match was(m.player) { Some(Job { what: Do::Guard(a, s), .. }) if away(a, at) < 1.0 => s, _ => {
                let eyes: Vec<[f32; 2]> = seen.iter().map(|s| s.1.at).collect();
                super::book::anchor(at, &eyes, homes[!side as usize], n.anchor, |p| bush(p, 5.0, &eyes))
            } };
            jobs[m.player as usize] = Some(Do::Guard(at, stand));
        }
        free.retain(|m| jobs[m.player as usize].is_none());
    }
    // ---- what cannot be won is given up in time, and something else is taken for it
    if n.concede > 0.0 && !ways.is_empty() {
        for m in ours.iter().filter(|m| led.contains(&m.player) && !has(m.tag, RESTS) && !team.leaving(m.player)) {
            if jobs[m.player as usize].is_some() { continue }
            let Some(g) = there(m.tag).ok().and_then(|u| goal(u)) else { continue };
            if !(g.kind == INTERACT || g.kind == BEACON && !is_a_tower(g.unit)) { continue }
            let (theirs, us) = (near(g.at, 16.0), ours.iter().filter(|o| away(o.at, g.at) < 16.0).count());
            if theirs == 0 || !(our_tier < their_tier && theirs >= us || theirs > us + 1) || away(g.at, m.at) < 3.0 && theirs <= us { continue }
            let worth = |k: usize| { let at = on_the_lane(&ways[k], side, fronts[k].at()); away(at, g.at) * 0.5 - away(at, m.at) * 0.5 + fronts[k].their_front.is_some() as i32 as f32 * 12.0
                - 15.0 * jobs.iter().flatten().filter(|j| matches!(j, Do::Lane(l, _) if *l as usize == k)).count() as f32 + if matches!(was(m.player), Some(Job { what: Do::Lane(l, Style::Cover), .. }) if l as usize == k) { 20.0 } else { 0.0 } };
            let k = (0..ways.len()).map(|k| (worth(k), k)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).unwrap().1;
            jobs[m.player as usize] = Some(Do::Lane(k as u8, Style::Cover));
        }
        free.retain(|m| jobs[m.player as usize].is_none());
    }

    // ---- a healer goes with those who need him most
    if n.with_others > 0.0 {
        for m in ours.iter().filter(|m| m.role == Role::Healer && free.iter().any(|f| f.player == m.player) && (n.with_others > 1.0 || !ours.iter().any(|o| o.player != m.player && away(o.at, m.at) < 14.0))) {
            let worth = |o: &Man| ours.iter().filter(|x| x.player != m.player && away(x.at, o.at) < 12.0).count() as f32 * 6.0 + near(o.at, 14.0) as f32 * 4.0 + (1.0 - o.part) * 6.0 - away(o.at, m.at) * 0.25
                + if matches!(was(m.player), Some(Job { what: Do::With(p), .. }) if p == o.player) { 8.0 } else { 0.0 };
            if let Some(o) = ours.iter().filter(|o| o.role != Role::Healer && !has(o.tag, RESTS)).max_by(|a, b| worth(a).total_cmp(&worth(b)).then(b.player.cmp(&a.player))) { jobs[m.player as usize] = Some(Do::With(o.player)) }
        }
        free.retain(|m| jobs[m.player as usize].is_none());
    }

    // ---- a wave of theirs nobody of ours stands at
    if n.covers > 0.0 {
        let at_a_wave = |m: &Man| (0..ways.len()).find(|k| fronts[*k].their_front.is_some_and(|t| away(m.at, on_the_lane(&ways[*k], side, t)) < 20.0));
        for k in 0..ways.len() {
            let Some(t) = fronts[k].their_front.filter(|t| *t < fronts[k].wall + n.covers) else { continue };
            let at = on_the_lane(&ways[k], side, t);
            let already = |m: &Man| matches!(was(m.player), Some(Job { what: Do::Lane(l, Style::Cover), .. }) if l as usize == k);
            // busy or not: somebody is there
            if ours.iter().any(|m| !already(m) && away(m.at, at) < 20.0) { continue }
            if near(at, 14.0) >= 2 { continue }
            let price = |m: &Man| away(m.at, at) - value(m) as f32 * 4.0 - if already(m) { 40.0 } else { 0.0 };
            // who stands alone before another wave stays there
            let who = free.iter().filter(|m| jobs[m.player as usize].is_none() && m.part > 0.4 && m.role != Role::Healer && away(m.at, at) < 80.0)
                .filter(|m| already(m) || at_a_wave(m).is_none_or(|l| ours.iter().any(|o| o.player != m.player && o.role != Role::Healer && away(o.at, on_the_lane(&ways[l], side, fronts[l].their_front.unwrap())) < 20.0)))
                .min_by(|a, b| price(a).total_cmp(&price(b)).then(a.player.cmp(&b.player)));
            if let Some(m) = who { jobs[m.player as usize] = Some(Do::Lane(k as u8, Style::Cover)) }
        }
        free.retain(|m| jobs[m.player as usize].is_none());
    }

    // ---- four together, one alone (guide, 0.6, 8.2, 8.11, 10.23): he keeps a lane at the edge, they clear the others one after the other
    if n.band > 0.0 && (our_tier as f32) < n.band && ways.len() >= 3 && !won && alive >= 4 {
        let men: Vec<&Man> = free.iter().copied().filter(|m| m.part > 0.35).collect();
        // how he and a lane at the edge go together; who has it keeps it
        let fits = |m: &Man, k: usize| value(m) as f32 * 6.0 - away(m.at, on_the_lane(&ways[k], side, fronts[k].at())) * 0.4 + if matches!(was(m.player), Some(Job { what: Do::Lane(l, Style::Cover), .. }) if l as usize == k) { 20.0 } else { 0.0 };
        let edges = [0, ways.len() - 1];
        if men.len() >= 3 {
            let (solo, edge) = men.iter().filter(|m| m.role != Role::Tank && m.role != Role::Healer).flat_map(|m| edges.map(|k| (*m, k))).max_by(|a, b| fits(a.0, a.1).total_cmp(&fits(b.0, b.1)).then(b.0.player.cmp(&a.0.player)).then(b.1.cmp(&a.1))).unwrap_or((men[0], 0));
            let band: Vec<&Man> = men.iter().copied().filter(|m| m.player != solo.player).collect();
            let many = band.len() as f32;
            let middle = band.iter().fold([0.0f32; 2], |c, m| [c[0] + m.at[0] / many, c[1] + m.at[1] / many]);
            // the wave that is nearest to our wall and to them; none to be seen: on to where the next one comes
            let worth = |k: usize| { let f = &fronts[k]; let at = on_the_lane(&ways[k], side, f.at());
                f.their_front.is_some() as i32 as f32 * 20.0 + (0.6 - f.at() / f.long).max(0.0) * 40.0 - away(middle, at) * 0.4
                + if band.iter().filter(|m| matches!(was(m.player), Some(Job { what: Do::Lane(l, _), .. }) if l as usize == k)).count() * 2 >= band.len() { 12.0 } else { 0.0 } };
            if let Some((_, k)) = (0..ways.len()).filter(|k| *k != edge).map(|k| (worth(k), k)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))) {
                jobs[solo.player as usize] = Some(Do::Lane(edge as u8, Style::Cover));
                for m in &band { jobs[m.player as usize] = Some(Do::Lane(k as u8, Style::Cover)) }
            }
        }
        free.retain(|m| jobs[m.player as usize].is_none());
    }

    // ---- lanes: who stays where, all of them weighed together, and nobody changes for a trifle
    let mut open: Vec<usize> = (0..ways.len()).collect();
    open.retain(|k| !jobs.iter().flatten().any(|j| matches!(j, Do::Lane(l, _) if *l as usize == *k)));
    // a lane somebody else of ours stands at already (a person, one of the game's own level)
    open.retain(|k| !ours.iter().any(|m| !led.contains(&m.player) && along(&ways[*k], m.at).1 < 6.0 && fronts[*k].their_front.is_some_and(|t| (on_the_way(&ways[*k], side, m.at) - t).abs() < 14.0)));
    let need = |k: usize| { let f = &fronts[k]; let t = f.at(); (if f.their_front.is_some() { 1.0 } else { 0.0 }) + (0.6 - t / f.long).max(0.0) * 2.0 + if f.their_front.is_some_and(|t| t < f.wall + 9.0) { 1.0 } else { 0.0 } + if f.hired[1] { n.hired } else { 0.0 } + near(on_the_lane(&ways[k], side, f.wall), 15.0).min(2) as f32 * 0.6 };
    open.sort_by(|a, b| need(*b).total_cmp(&need(*a)).then(a.cmp(b)));
    // with two on the map the lanes come first, with five there is somebody left for more
    let alone: Vec<&Man> = free.iter().copied().filter(|m| m.part > 0.35).collect();
    let lanes_wanted = open.len().min(alone.len()).min(if won { 1 } else { 9 });
    let worth = |m: &Man, k: usize| {
        let at = on_the_lane(&ways[k], side, fronts[k].at());
        let stays = match was(m.player) { Some(Job { what: Do::Lane(l, _), .. }) if l as usize == k => 24.0, _ => 0.0 };
        value(m) as f32 * 5.0 + stays + need(k) * 12.0 - away(m.at, at) * 0.5
    };
    let mut best = (f32::MIN, Vec::new());
    share(0, &open, lanes_wanted, &mut Vec::new(), alone.len(), &|m, k| worth(alone[m], k), 0.0, &mut best);
    for (k, m) in best.1.iter().enumerate() { if let Some(m) = m { jobs[alone[*m].player as usize] = Some(Do::Lane(open[k] as u8, Style::Clear)) } }
    free.retain(|m| jobs[m.player as usize].is_none());

    // ---- the rest go round together, to the lane where most is to be had
    if !free.is_empty() {
        let middle = { let n = free.len() as f32; free.iter().fold([0.0f32; 2], |c, m| [c[0] + m.at[0] / n, c[1] + m.at[1] / n]) };
        let hardest = (0..ways.len()).max_by(|a, b| {
            let worth = |k: usize| need(k) * 20.0 + if fronts[k].hired[0] { 14.0 } else { 0.0 } + if won { fronts[k].at() * 0.5 } else { 0.0 } - away(middle, on_the_lane(&ways[k], side, fronts[k].at())) * 0.4
                + if free.iter().any(|m| matches!(was(m.player), Some(Job { what: Do::Lane(l, _), .. }) if l as usize == k)) { 14.0 } else { 0.0 };
            worth(*a).total_cmp(&worth(*b)).then(b.cmp(a))
        }).unwrap_or(0);
        for m in &free { jobs[m.player as usize] = Some(Do::Lane(hardest as u8, Style::Clear)) }
    }

    // ---- how each lane is played
    let on_lane = |l: u8| jobs.iter().flatten().filter(|j| matches!(j, Do::Lane(k, _) if *k == l)).count();
    // those of ours who can leave where they are: a frozen lane is a bait, and without a second one near it only costs the wall behind it
    let can_come: Vec<(u8, [f32; 2])> = ours.iter().filter(|m| !m.busy && fit(m) && !holds(m) && match jobs[m.player as usize] { Some(Do::Lane(l, _)) => on_lane(l) > 1, _ => false }).map(|m| (m.player, m.at)).collect();
    for m in &ours {
        let Some(Do::Lane(k, style)) = jobs[m.player as usize] else { continue };
        if style == Style::Cover { continue }
        let f = &fronts[k as usize];
        let at = on_the_lane(&ways[k as usize], side, f.at());
        let (against, with) = (near(at, 16.0), ours.iter().filter(|o| away(o.at, at) < 16.0).count().max(1));
        // nobody can come: they are dead, or were just seen elsewhere
        let safe = against == 0 && (unseen == 0 || alive <= 2 || unseen < with || dead > ours_dead);
        // whoever is not seen may be on his way here
        if n.wary > 0.0 && against == 0 && unseen >= 2 && alive >= 4 && !safe && ours.iter().filter(|o| away(o.at, m.at) < 14.0).count() < 2 {
            let t = on_the_way(&ways[k as usize], side, m.at);
            if along(&ways[k as usize], m.at).1 < 12.0 && t > f.long * 0.5 + n.wary { jobs[m.player as usize] = Some(Do::Back(on_the_lane(&ways[k as usize], side, f.long * 0.45))); continue }
        }
        let style = if safe || f.hired[0] && !f.hired[1] && with >= against { Style::Push } else if without & 1 == 0 && with == 1 && against == 1 && away(m.at, at) < 16.0 && can_come.iter().any(|o| o.0 != m.player && away(o.1, at) < 45.0) && f.at() < f.wall + 18.0 && f.their_front.is_some_and(|t| t > f.wall + 8.0) { Style::Freeze } else { Style::Clear };
        jobs[m.player as usize] = Some(Do::Lane(k, style));
    }
    if n.squad > 0.0 || n.objectives > 0.0 || n.timing > 0.0 {
        team.assign(side, &ours, &fronts, &seen, our_tier, their_tier, alive, &memory.jobs, &mut jobs, now, sky);
    }
    if n.shared() { team.publish(&ours, &jobs, now, side, sky, our_tier, their_tier) }
    if says() && now % 160 == 0 {
        let told: Vec<String> = fronts.iter().map(|f| format!("[wall {:.0} ours {:.0}@{:.0} theirs {:.0}@{:.0} wall {:.0}]", f.wall, f.ours, f.our_front.unwrap_or(0.0), f.theirs, f.their_front.unwrap_or(0.0), f.their_wall)).collect();
        let who: Vec<String> = ours.iter().map(|m| format!("{}:{:.0},{:.0} {:.1} {}", m.player, m.at[0], m.at[1], m.part, match jobs[m.player as usize] { None => if m.busy { format!("busy {}", there(m.tag).ok().and_then(|u| goal(u)).map_or(99, |g| g.kind)) } else { "-".into() }, Some(Do::Lane(k, s)) => format!("lane{k} {s:?}"), Some(Do::Camp(a)) => format!("camp {:.0},{:.0}", a[0], a[1]), Some(Do::Gank(p, _)) => format!("gank {p}"), Some(Do::Join(a, _)) => format!("join {:.0},{:.0}", a[0], a[1]), Some(Do::Back(_)) => "back".into(), Some(Do::With(p)) => format!("with {p}"), Some(Do::Stage(at, _)) => format!("stage {:.0},{:.0}", at[0], at[1]), Some(Do::Guard(_, at)) => format!("guard {:.0},{:.0}", at[0], at[1]) })).collect();
        eprintln!("DIARY {now} {} {} | {} alive, {} seen now, {unseen} not | {}", if side { "red" } else { "blue" }, told.join(" "), alive, seen.iter().filter(|s| now - s.1.when < 16).count(), who.join("; "));
    }
    for p in led {
        let new = jobs[*p as usize];
        let same = |a: Do, b: Do| match (a, b) { (Do::Lane(a, _), Do::Lane(b, _)) => a == b, (Do::Camp(a), Do::Camp(b)) | (Do::Stage(a, _), Do::Stage(b, _)) | (Do::Guard(a, _), Do::Guard(b, _)) => a == b, (Do::Gank(a, _), Do::Gank(b, _)) => a == b, (Do::With(a), Do::With(b)) => a == b, (Do::Join(..), Do::Join(..)) | (Do::Back(_), Do::Back(_)) => true, _ => false };
        let old = memory.jobs[*p as usize];
        if says() && old.map(|j| j.what) != new { eprintln!("JOB {now} {p} {new:?}") }
        memory.jobs[*p as usize] = new.map(|what| Job { what, since: old.filter(|o| same(o.what, what)).map_or(now, |o| o.since) });
    }
}

// ---- a hero goes about it
/// On his lane the wave is his business as long as nobody of theirs is within reach.
pub(super) unsafe fn holds_a_lane(player: u8) -> bool { matches!((*std::ptr::addr_of!(MEMORY)).jobs[player as usize], Some(Job { what: Do::Lane(..), .. })) }
/// What the job asks of him now; nothing: the game's own tree goes on.
pub(super) unsafe fn work(player: u8, u: u64, me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky) -> Option<Next> {
    let memory: &Memory = &*std::ptr::addr_of!(MEMORY);
    let job = memory.jobs[player as usize]?;
    let ways = lanes();
    match job.what {
        Do::Stage(at, stand) => {
            let ready = ours.iter().filter(|o| away(o.at, at) < 12.0).count() >= 3;
            let interact = goal(u).is_some_and(|g| away(g.at, at) < 3.0 && matches!(g.kind, INTERACT | BEACON));
            if interact && away(me.at, at) < 12.0 && (ready || foes.is_empty()) { return None }
            if away(me.at, stand) < 2.0 { return Some(Next::Wait) }
            Some(ride(me, foes, stand))
        }
        Do::Back(to) => Some(Next::Go(to)),
        Do::Guard(_, stand) => Some(if away(me.at, stand) < 1.5 { Next::Wait } else { ride(me, foes, stand) }),
        Do::With(whom) => {
            let at = place_of(fighter(whom)?);
            // well up to him before he is let go: else the game leads him off, we fetch him back, and so on at the edge
            if away(me.at, at) < if numbers(side).firm > 0.0 && has(me.tag, HANDS) { 5.0 } else { 8.0 } { return None }
            // on our side of him
            let (to, far) = (home(player), away(at, home(player)).max(0.1));
            Some(ride(me, foes, [at[0] + (to[0] - at[0]) / far * 3.0, at[1] + (to[1] - at[1]) / far * 3.0]))
        }
        Do::Join(at, foe) => {
            // the tank in front, the others behind him
            let first = me.reach < LONG && !me.heals;
            let to = if first { at } else { let far = away(at, foe).max(0.1); let back = 3.0; [at[0] + (at[0] - foe[0]) / far * back, at[1] + (at[1] - foe[1]) / far * back] };
            if away(me.at, to) < if numbers(side).firm > 0.0 && !has(me.tag, HANDS) { 6.0 } else { 3.0 } { None } else { Some(ride(me, foes, to)) }
        }
        Do::Gank(prey, wait) => {
            let sight = memory.seen[prey as usize]?;
            let with = ours.iter().filter(|o| away(o.at, me.at) < 12.0).count();
            let far = away(sight.at, me.at);
            // together, or he is so far forward that nobody has to wait
            if with >= 2 || far < 9.0 && numbers(side).squad <= 0.0 { return Some(ride(me, foes, sight.at)) }
            if away(me.at, wait) < 1.0 { return Some(Next::Wait) }
            Some(ride(me, foes, wait))
        }
        Do::Camp(at) => {
            let guards: Vec<&Creep> = sky.guards.iter().filter(|g| away(g.at, at) < 11.0).collect();
            if guards.is_empty() { return Some(if away(me.at, at) < 1.0 { Next::Wait } else { ride(me, foes, at) }) }
            if away(me.at, at) > 14.0 { return Some(ride(me, foes, at)) }
            // nobody begins alone what was given to several; ten seconds are enough to come
            let late = (1..=10u8).filter(|p| *p != player).any(|p| matches!(memory.jobs[p as usize], Some(Job { what: Do::Camp(other), .. }) if other == at) && fighter(p).is_some_and(|t| away(place_of(t), at) > 18.0));
            if late && super::super::super::LOOP - job.since < 160 { return Some(Next::Wait) }
            strike(u, me, &guards, side, sky)
        }
        Do::Lane(k, style) => {
            // the game's own tree walks a lane, clears it and besieges well by itself: led by the captain a side did all of it worse
            // (a wave nobody was at is another thing: the tree would go back to where it was)
            if style == Style::Clear && numbers(side).squad <= 0.0 { return None }
            let lane = ways.get(k as usize)?;
            let f = front(lane, ways, side, sky);
            let mine = |at: [f32; 2]| along(lane, at).1 < 9.0;
            let creeps: Vec<&Creep> = sky.creeps.iter().filter(|c| c.red != side && mine(c.at) && away(c.at, me.at) < 14.0).collect();
            let t = on_the_way(lane, side, me.at);
            let clash = f.at();
            let reach = me.reach + me.radius;
            // where one stands: behind the own minions, as far off as the weapon goes, and not further than is safe
            let mut stand = clash - if me.reach < LONG { 1.0 } else { reach * 0.8 };
            if f.our_front.is_none() && f.their_front.is_none() { stand = stand.min(f.wall.max(f.long * 0.35)) }
            if numbers(side).squad > 0.0 && f.their_front.is_none() && f.our_front.is_some() && f.ours == 0.0 {
                stand = stand.min(f.long * 0.5);
            }
            if style == Style::Push && f.ours > 0.0 { stand = stand.max(f.our_front.unwrap_or(clash) - 1.0) }
            // nobody of ours before a tower: not under it
            let cover = f.our_front.is_some_and(|o| o > f.their_wall - 8.0) && f.ours > 0.0;
            if !cover { stand = stand.min(f.their_wall - 11.0) }
            let to = on_the_lane(lane, side, stand);
            if numbers(side).squad > 0.0 && away(me.at, to) > 16.0 && t < stand - 16.0 {
                return Some(ride(me, foes, to))
            }
            if away(me.at, to) > 16.0 && creeps.is_empty() { return Some(ride(me, foes, to)) }
            // the experience that lies there: whoever is nearest of ours, unless it is under their tower or somebody of theirs keeps it
            let globe = sky.globes.iter().filter(|g| g.0 == side && away(g.1, me.at) < 15.0 && mine(g.1)).map(|g| g.1)
                .filter(|g| on_the_way(lane, side, *g) < f.their_wall - 5.0 || cover)
                .filter(|g| foes.iter().all(|x| away(x.at, *g) > x.reach + 2.0) || me.part > 0.6 && foes.len() < 2)
                .filter(|g| ours.iter().all(|o| o.tag == me.tag || away(o.at, *g) > away(me.at, *g)))
                .min_by(|a, b| away(*a, me.at).total_cmp(&away(*b, me.at)));
            if let Some(globe) = globe.filter(|g| away(*g, me.at) > DRAWS - 0.7) {
                let far = away(globe, me.at);
                // a shooter goes between two shots
                if me.reach < LONG || creeps.is_empty() || left(&(me.tag as u64) as *const u64 as u64) > 0.2 || far > 9.0 { return Some(Next::Go(globe)) }
            }
            // the wall itself, while our wave stands before it and is the stronger one there and nobody stronger is about
            let beside = ours.iter().filter(|o| away(o.at, me.at) < 12.0).count().max(1);
            if style != Style::Freeze && cover && foes.len() <= beside.saturating_sub(1).max(if me.part > 0.6 { 1 } else { 0 }) && (creeps.is_empty() || f.theirs < f.ours * 0.8) {
                if let Some(wall) = sky.gates.iter().chain(&sky.walls).filter(|w| w.red != side && away(w.at, me.at) < 14.0).min_by(|a, b| { let far = |w: &Creep| (away(w.at, me.at) - reach).max(0.0) * 400.0 + w.life; far(a).total_cmp(&far(b)).then(a.tag.cmp(&b.tag)) }) { return Some(Next::Shoot(wall.tag)) }
            }
            // frozen: only what is too many dies; the others stay to die later or never
            let hold = style == Style::Freeze && f.their_front.is_some_and(|x| x > f.wall + 9.0) && f.theirs < f.ours + 900.0;
            // but what falls anyway falls by the hero's hand: that is its experience
            if hold {
                let blow = native(DAMAGE, &[&(me.tag as u64) as *const u64 as u64, 1, 0, 0]) as i32 as f32 / 4096.0;
                if let Some(c) = creeps.iter().filter(|c| c.life <= blow * 1.1 && away(c.at, me.at) < reach + c.radius + 2.0).min_by(|a, b| away(a.at, me.at).total_cmp(&away(b.at, me.at))) { return Some(Next::Shoot(c.tag)) }
            }
            if !creeps.is_empty() && !hold { if let Some(next) = strike(u, me, &creeps, side, sky) { if t < stand + 3.0 || me.reach < LONG { return Some(next) } } }
            if hold {
                // near enough for the experience of those that die, out of reach of who stands there
                let back = on_the_lane(lane, side, (clash - DRAWS + 1.0).max(f.wall));
                return Some(if away(me.at, back) < 1.5 { Next::Wait } else { Next::Go(back) })
            }
            Some(if away(me.at, to) < 1.5 { Next::Wait } else { ride(me, foes, to) })
        }
    }
}
/// There, on horseback when it is far.
unsafe fn ride(me: &Body, foes: &[Body], to: [f32; 2]) -> Next {
    if away(me.at, to) > RIDES && foes.is_empty() && !has(me.tag, "Mounted") && super::super::super::LOOP % 48 == 0 { return Next::Use("Mount") }
    Next::Go(to)
}
/// At minions, guards: the one that is nearly down and near, with the weapon; an ability where it takes several.
unsafe fn strike(u: u64, me: &Body, all: &[&Creep], side: bool, sky: &Sky) -> Option<Next> {
    let cell = &(me.tag as u64) as *const u64 as u64;
    if native(WEAPONS, &[cell]) == 0 { return None }
    // the hired men first: the giants among them shoot a tower down from where it does not reach them, and the wave falls by the tower itself
    let bodies: Vec<Body> = all.iter().map(|c| Body { tag: c.tag, at: c.at, radius: c.radius, part: if c.hired { 0.15 } else { 1.0 }, life: c.life, reach: c.reach, heals: false }).collect();
    if let Some(next) = clear(u, me, &bodies, side, sky) { return Some(next) }
    let left = left(cell);
    let target = bodies.iter().min_by(|a, b| { let worth = |f: &Body| f.life * f.part * (1.0 + 0.5 * (gap(me, f) - me.reach).max(0.0)); worth(a).total_cmp(&worth(b)).then(a.tag.cmp(&b.tag)) })?;
    // out of the reach of who hits hand to hand, between two shots
    if me.reach >= LONG && left > 4.0 / A_SECOND { if let Some(near) = bodies.iter().filter(|f| f.reach < LONG && gap(me, f) < f.reach + 1.0).min_by(|a, b| gap(me, a).total_cmp(&gap(me, b))) { if let Some(to) = back(me, near) { return Some(Next::Go(to)) } } }
    Some(Next::Shoot(target.tag))
}

/// For a look at what the game itself decides and what the captain does: PLAY_GOALS=1.
pub fn says() -> bool { static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *ON.get_or_init(|| std::env::var_os("PLAY_GOALS").is_some()) }
pub unsafe fn told() {
    gates();
    stacks();
    if !says() { return }
    let now = super::super::super::LOOP;
    // the script's table of handles: how many of its places are taken (when it is full the engine stands still for good)
    if now % 960 == 0 {
        let used = r32(img(0x4120994)) as u64;
        let mut kinds = std::collections::BTreeMap::<u16, u32>::new();
        for k in (0..used).filter(|k| r64(img(0x4020990) + 16 * k + 8) != 0) { *kinds.entry(r16(img(0x4020990) + 16 * k + 6)).or_default() += 1 }
        eprintln!("HANDLES {now} {} of {used} ever, by kind {kinds:?}", kinds.values().sum::<u32>())
    }
    if now == 400 { for (k, l) in lanes().iter().enumerate() { eprintln!("LANE {k} {:.0} cells, {:?} ... {:?}; {} cells of bushes", long(l), l[0], l[l.len() - 1], (0..65536).filter(|c| is_bush([(c % 256) as f32, (c / 256) as f32])).count()) } }
    for p in 1..=10u8 {
        let Some(tag) = fighter(p) else { continue };
        let Ok(u) = there(tag) else { continue };
        let Some(c) = goal_cell(u) else { continue };
        let key = [r32(c), r32(c + 8), r32(c + 0x14)];
        static mut LAST: [[u32; 3]; 11] = [[0; 3]; 11];
        if LAST[p as usize] == key && now % 160 != 0 { continue }
        LAST[p as usize] = key;
        let at = place_of(tag);
        eprintln!("GOAL {now} {p} {:.0} {:.0} {:x} {:?}", at[0], at[1], r64(c), goal(u).unwrap());
    }
}
/// A match without a person never sees the end of the map's introduction, and the gates stay shut. PLAY_GATES=LOOP opens them there with the
/// script's own action for it. It waits a second before it speaks, which a function called from here cannot: by then all is done but the words.
/// Of this match alone (live.rs, `beside`).
static mut GATES: Option<u32> = None;
pub unsafe fn gates_at(at: Option<u32>) { GATES = at }
unsafe fn gates() {
    static AT: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    if GATES.or(*AT.get_or_init(|| std::env::var("PLAY_GATES").ok().and_then(|x| x.parse().ok()))) != Some(super::super::super::LOOP) { return }
    eprintln!("GATES {:?}", script("libGame_gt_OpenTheGatesOpenTheGatesTimerExpires_Func", &[1, 1]));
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
