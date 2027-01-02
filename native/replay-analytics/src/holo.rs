//! What the holograms over a running match need (the client's ar/): every fight in detail, who was hit by whom and when, every button and where
//! it was aimed, who came from where, who fell first and what stood behind it; and of the whole match the ways of the ten, the reach of
//! the buildings, the experience nobody took. All of it by loop, so it can be shown right where the match stands.
use crate::context::*;
use crate::recording::{index, Recording, Use, HEROIC};
use crate::report::{clock, round, Report};
use crate::source::Input;
use crate::telemetry::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION: u32 = 1;
/// One place of the ways in so many loops.
pub const EVERY: Tick = 8;
/// As near as this an enemy has come at one, in cells: beyond any melee weapon's reach with both bodies (as c_fights::DIVE).
const DIVE: f32 = 4.0;
/// Who is farther than this from where the blows fall is not in the fight: more than any hero's ability reaches that is no shot over the whole map.
const NEAR: f32 = 20.0;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Person { pub place: u8, pub team: u8, pub hero: String, pub unit: String, pub role: String, /// its body, its weapon from edge to edge, what it sees
    pub body: f32, pub weapon: f32, pub sight: f32, /// how far its own healing reached others in this match; none: it healed nobody
    pub heals: Option<f32> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tower { pub team: u8, pub at: [f32; 2], pub body: f32, pub reach: f32, pub came: u32, pub gone: u32 }
/// A button that was pressed. `to`: the place it was aimed at; `whom`: the hero.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cast { pub at: u32, pub player: u8, pub slot: String, pub ability: String, pub from: [f32; 2], pub to: Option<[f32; 2]>, pub whom: Option<u8>, /// the enemies its effects hurt within three seconds
    pub hits: Vec<u8>, /// its area where it lands, 0: none
    pub area: f32, /// aimed at a point with an enemy in reach: a hit or a miss
    pub shot: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hold { pub from: u32, pub until: u32, pub by: u8, pub whom: u8 }
/// A side hits one target for a while.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Focus { pub from: u32, pub until: u32, pub team: u8, pub target: u8, pub by: Vec<u8>, /// of all the side dealt meanwhile, 0..1
    pub share: f32 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way { #[default] Front, Side, Behind }
/// An enemy came at a shooter or a healer.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Dive { pub at: u32, pub by: u8, pub whom: u8, pub from: Way, pub path: Vec<[f32; 2]>, pub killed: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fall { pub at: u32, pub whom: u8, pub place: [f32; 2], /// who hit it in its last five seconds and with what share, the most first
    pub by: Vec<(u8, f32)>, /// what stood behind it, in words
    pub why: Vec<String> }
/// How far those of a side who hold it together stood from each other, once in `EVERY` loops of the fight; below 0: one of the two was dead.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Line { pub team: u8, pub a: u8, pub b: u8, pub far: Vec<f32>, /// a healer's reach to the other, when `a` is one
    pub reach: Option<f32> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Bout {
    pub from: u32, pub until: u32, pub at: [f32; 2], pub players: Vec<u8>, /// three and more of each side
    pub large: bool, /// 1, 2; 0: as many fell on both sides
    pub winner: u8, pub deaths: [u32; 2], pub damage: [f64; 2], pub focused: [Option<f64>; 2],
    /// Who began it and at whom.
    pub opened: Option<(u8, u8)>,
    /// Who was there when it was decided (two seconds before the first fell, else when half of the damage was dealt), by side; who was dead or away.
    pub judged: u32, pub there: [Vec<u8>; 2], pub away: Vec<u8>,
    pub focus: Vec<Focus>, pub dives: Vec<Dive>, pub falls: Vec<Fall>, pub lines: Vec<Line>,
    /// Ultimates ready when it began that nobody pressed in it.
    pub kept: Vec<u8>,
    /// By place: dealt to heroes, taken from them, healed.
    pub dealt: Vec<f64>, pub taken: Vec<f64>, pub healed: Vec<f64>,
    /// What decided it: the side it is said of (0: both), the words.
    pub said: Vec<(u8, String)>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lost { pub at: u32, pub team: u8, pub place: [f32; 2], pub xp: f32 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Holo {
    pub version: u32, pub gates: u32, pub end: u32, pub first: u32, pub every: u32, pub people: Vec<Person>, pub towers: Vec<Tower>,
    /// By place: x and y in tenths, one pair every `every` loops from `first` on; -1: dead or not there.
    pub ways: Vec<Vec<[i16; 2]>>,
    /// By place, as `ways`: the share of its life, 0..=100.
    pub lives: Vec<Vec<u8>>,
    pub bouts: Vec<Bout>, pub casts: Vec<Cast>, pub holds: Vec<Hold>, pub lost: Vec<Lost>,
    /// The lanes, the experience, the camps; a match gone through before there was this has none.
    #[serde(default)] pub land: Option<crate::land::Land>,
}

fn cut(v: f32) -> f32 { (v * 10.0).round() / 10.0 }
fn short(p: [f32; 2]) -> [f32; 2] { [cut(p[0]), cut(p[1])] }
fn middle(all: &[[f32; 2]]) -> Option<[f32; 2]> { let n = all.len() as f32; (n > 0.0).then(|| [all.iter().map(|p| p[0]).sum::<f32>() / n, all.iter().map(|p| p[1]).sum::<f32>() / n]) }

pub fn holo(rec: &Recording, set: Settings) -> Holo {
    let c = Context::new(rec, set);
    let game = &rec.source.game;
    let kind = |k: &str| rec.source.catalog.units.get(k);
    let casts = casts(&c);
    let people: Vec<Person> = game.heroes.iter().map(|h| {
        let own = kind(&h.unit);
        Person { place: h.place, team: h.team + 1, hero: h.name.clone(), unit: h.unit.clone(), role: rec.role(h.place).to_owned(), body: own.map_or(0.0, |k| k.radius), weapon: own.map_or(0.0, |k| k.weapon), sight: own.map_or(0.0, |k| k.sight), heals: heals(rec, h.place) }
    }).collect();
    let ticks: Vec<Tick> = (rec.first..rec.end()).step_by(EVERY as usize).collect();
    Holo {
        version: VERSION, gates: game.gates, end: rec.end(), first: rec.first, every: EVERY,
        towers: rec.structures.iter().map(|s| Tower { team: s.team + 1, at: short(s.place), body: kind(&s.kind).map_or(1.0, |k| k.radius), reach: s.range, came: s.came, gone: s.gone }).collect(),
        ways: (1..=10u8).map(|p| ticks.iter().map(|t| { let h = rec.hero(p, *t); if h.here && h.alive { h.at.map(|v| (v * 10.0).round() as i16) } else { [-1; 2] } }).collect()).collect(),
        lives: (1..=10u8).map(|p| ticks.iter().map(|t| { let h = rec.hero(p, *t); if h.alive && h.life_max > 0.0 { (100.0 * h.life / h.life_max).round().clamp(0.0, 100.0) as u8 } else { 0 } }).collect()).collect(),
        bouts: c.clashes.iter().map(|clash| bout(&c, clash, &people, &casts)).collect(),
        holds: rec.control.iter().filter(|e| e.end > e.start && index(e.source).is_some()).map(|e| Hold { from: e.start, until: e.end, by: e.source, whom: e.target }).collect(),
        lost: c.globes.iter().filter(|g| g.taken.is_none()).map(|g| Lost { at: g.at, team: g.team + 1, place: short(g.place), xp: cut(g.xp) }).collect(),
        land: Some(crate::land::land(&c)),
        people, casts,
    }
}
/// As far as those abilities reach whose effects healed another hero.
fn heals(rec: &Recording, player: PlayerId) -> Option<f32> {
    let unit = &rec.source.game.heroes[player as usize - 1].unit;
    let used: BTreeSet<&String> = rec.heals.iter().filter(|h| h.player == player && h.hero && h.target_player != player && index(h.target_player).is_some() && rec.own_heal(player, h.effect)).filter_map(|h| rec.effects.get(h.effect as usize)).collect();
    let reach = rec.source.catalog.abilities.iter().filter(|a| a.unit == *unit && a.slot != HEROIC && a.effects.keys().any(|e| used.contains(e))).map(|a| if a.range < 100.0 { a.range + if a.range > 0.0 { 0.0 } else { a.radius } } else { 0.0 }).fold(0.0, f32::max);
    // a talent of a fighter that heals one beside it is no healer's reach
    (reach > 0.0 && matches!(rec.role(player), "Healer" | "Support")).then_some(reach)
}
/// What the order behind a use was aimed at.
fn aim(c: &Context, u: &Use) -> (Option<[f32; 2]>, Option<u8>) {
    let rec = c.rec;
    let from = rec.commands.partition_point(|x| x.0 + 2 * SECOND < u.at);
    let last = rec.commands[from..].iter().take_while(|x| x.0 <= u.at).filter(|x| x.1 == u.player).filter_map(|x| match &x.2 {
        Input::Order { ability: Some((link, _)), point, unit } if rec.abilities.get(*link as usize).is_some_and(|a| *a == rec.ability(u).ability) => Some((*point, *unit)),
        _ => None,
    }).last();
    let Some((point, unit)) = last else { return (None, None) };
    let whom = unit.and_then(|tag| (1..=10u8).find(|p| rec.hero(*p, u.at).tag == tag));
    (whom.map(|p| rec.hero(p, u.at).at).or(point), whom)
}
fn casts(c: &Context) -> Vec<Cast> {
    let rec = c.rec;
    rec.uses.iter().filter(|u| matches!(rec.ability(u).slot.as_str(), "Ability1" | "Ability2" | "Ability3" | HEROIC | "Trait" | "Active")).map(|u| {
        let (a, me, (to, whom)) = (rec.ability(u), rec.hero(u.player, u.at).at, aim(c, u));
        let mut hits: Vec<u8> = rec.damage[rec.damage.partition_point(|d| d.tick < u.at)..].iter().take_while(|d| d.tick <= u.at + ticks(3.0))
            .filter(|d| d.player == u.player && d.hero && rec.team(d.victim_player) != rec.team(u.player) && index(d.victim_player).is_some() && rec.effects.get(d.effect as usize).is_some_and(|e| a.effects.contains_key(e))).map(|d| d.victim_player).collect();
        hits.sort_unstable();
        hits.dedup();
        let reach = if a.range < 100.0 { a.range + a.radius } else { c.sight(u.player) };
        let near = (1..=10u8).any(|e| rec.team(e) != rec.team(u.player) && rec.hero(e, u.at).alive && far(rec.hero(e, u.at).at, me) <= reach);
        // it can only miss when it can hit: an ability without any effect that hurt someone in this match is no shot
        let hurts = rec.damage.iter().any(|d| d.player == u.player && d.hero && rec.effects.get(d.effect as usize).is_some_and(|e| a.effects.contains_key(e)));
        Cast { at: u.at, player: u.player, slot: a.slot.clone(), ability: a.ability.clone(), from: short(me), to: to.map(short), whom, hits, area: if a.radius < 100.0 { cut(a.radius) } else { 0.0 }, shot: to.is_some() && whom.is_none() && near && hurts }
    }).collect()
}

fn bout(c: &Context, clash: &Clash, people: &[Person], casts: &[Cast]) -> Bout {
    let rec = c.rec;
    let end = clash.until.min(rec.end() - 1);
    let mut out = Bout { from: clash.from, until: clash.until, at: short(clash.place), players: clash.players.iter().copied().collect(), large: clash.large(rec), dealt: vec![0.0; 10], taken: vec![0.0; 10], healed: vec![0.0; 10], ..Bout::default() };
    for d in clash.damage.iter().map(|k| &rec.damage[*k]) {
        let sum = (d.amount + d.absorbed) as f64;
        if let Some(k) = index(d.player) { out.dealt[k] += sum }
        if let Some(k) = index(d.victim_player) { out.taken[k] += sum }
        if let Some(t) = rec.team(d.player) { out.damage[t as usize] += sum }
    }
    for h in rec.heals.iter().filter(|h| (clash.from..=end).contains(&h.tick) && h.hero && rec.own_heal(h.player, h.effect)) { if let Some(k) = index(h.player) { out.healed[k] += h.amount as f64 } }
    out.damage = out.damage.map(round);
    for all in [&mut out.dealt, &mut out.taken, &mut out.healed] { for v in all.iter_mut() { *v = v.round() } }
    out.focused = [0, 1].map(|t| crate::c_fights::focused(c, clash, t).map(round));
    out.deaths = [0u8, 1].map(|t| clash.deaths.iter().filter(|d| rec.team(d.1) == Some(t)).count() as u32);
    out.winner = match out.deaths[0].cmp(&out.deaths[1]) { std::cmp::Ordering::Less => 1, std::cmp::Ordering::Greater => 2, _ => 0 };
    let first = clash.damage.first().map(|k| &rec.damage[*k]).map(|d| (d.tick, d.player, d.victim_player));
    let held = rec.control.iter().filter(|e| (clash.from..=end).contains(&e.start) && clash.players.contains(&e.source) && clash.players.contains(&e.target)).map(|e| (e.start, e.source, e.target)).min();
    out.opened = first.into_iter().chain(held).min().map(|x| (x.1, x.2));
    let half = { let (all, mut sum) = (out.damage[0] + out.damage[1], 0.0); clash.damage.iter().map(|k| &rec.damage[*k]).find(|d| { sum += (d.amount + d.absorbed) as f64; 2.0 * sum >= all }).map_or(clash.from, |d| d.tick) };
    out.judged = clash.deaths.iter().map(|d| d.0.saturating_sub(ticks(2.0))).min().unwrap_or(half).max(clash.from);
    let blows: Vec<[f32; 2]> = clash.damage.iter().map(|k| &rec.damage[*k]).filter(|d| d.tick.abs_diff(out.judged) <= ticks(3.0)).map(|d| rec.hero(d.victim_player, d.tick).at).collect();
    let place = middle(&blows).unwrap_or(clash.place);
    for h in &rec.source.game.heroes {
        let now = rec.hero(h.place, out.judged);
        // one may help from afar (Abathur by what he puts on another)
        let near = |t: Tick| t.abs_diff(out.judged) <= ticks(5.0);
        let helps = clash.damage.iter().map(|k| &rec.damage[*k]).any(|d| d.player == h.place && near(d.tick)) || rec.heals.iter().any(|x| x.player == h.place && x.hero && near(x.tick) && clash.players.contains(&x.target_player));
        if now.alive && (helps || far(now.at, place) <= NEAR) { out.there[h.team as usize].push(h.place) } else { out.away.push(h.place) }
    }
    out.focus = focus(c, clash);
    out.dives = dives(c, clash);
    out.falls = clash.deaths.iter().map(|d| fall(c, clash, d.0, d.1, people)).collect();
    out.falls.sort_by_key(|f| f.at);
    out.lines = lines(c, clash, people);
    out.kept = clash.players.iter().copied().filter(|p| {
        let Some((since, ability)) = rec.heroic(*p) else { return false };
        since <= clash.from && rec.heroic_ready(*p, ability, clash.from) && !casts.iter().any(|x| x.player == *p && x.slot == HEROIC && (clash.from.saturating_sub(SECOND)..=clash.until + SECOND).contains(&x.at))
    }).collect();
    out.said = said(c, &out);
    out
}
/// Whom each side hit the most within the last seconds, as long as it stayed the same.
fn focus(c: &Context, clash: &Clash) -> Vec<Focus> {
    let (rec, window) = (c.rec, ticks(c.set.focus_window));
    let mut out = Vec::new();
    for team in 0..2u8 {
        let blows: Vec<_> = clash.damage.iter().map(|k| &rec.damage[*k]).filter(|d| rec.team(d.player) == Some(team)).collect();
        let mut now: Option<(Focus, f32, u32)> = None;
        let mut close = |f: Option<(Focus, f32, u32)>| if let Some((mut f, sum, n)) = f { f.share = (sum / n as f32 * 100.0).round() / 100.0; f.by.sort_unstable(); out.push(f) };
        for t in (clash.from..=clash.until).step_by(4) {
            let (mut by, mut who, mut all) = (BTreeMap::<u8, f32>::new(), BTreeMap::<u8, BTreeSet<u8>>::new(), 0.0);
            for d in blows.iter().filter(|d| d.tick <= t && d.tick + window > t) { let sum = d.amount + d.absorbed; *by.entry(d.victim_player).or_default() += sum; who.entry(d.victim_player).or_default().insert(d.player); all += sum }
            let top = by.iter().max_by(|a, b| a.1.total_cmp(b.1)).filter(|x| all > 0.0 && *x.1 / all >= 0.5 && who[x.0].len() >= 2).map(|x| (*x.0, *x.1 / all));
            match (top, &mut now) {
                (Some((target, share)), Some((f, sum, n))) if f.target == target => { f.until = t; *sum += share; *n += 1; for p in &who[&target] { if !f.by.contains(p) { f.by.push(*p) } } }
                (Some((target, share)), _) => { close(now.take()); now = Some((Focus { from: t, until: t, team: team + 1, target, by: who[&target].iter().copied().collect(), share: 0.0 }, share, 1)) }
                (None, _) => close(now.take()),
            }
        }
        close(now.take());
    }
    out.retain(|f| f.until - f.from >= SECOND / 2);
    out.sort_by_key(|f| (f.from, f.team));
    out
}
fn dives(c: &Context, clash: &Clash) -> Vec<Dive> {
    let rec = c.rec;
    let mut out: Vec<Dive> = Vec::new();
    for whom in clash.players.iter().copied().filter(|p| matches!(rec.role(*p), "RangedAssassin" | "Healer" | "Support")) {
        for by in clash.players.iter().copied().filter(|p| rec.team(*p) != rec.team(whom) && !matches!(rec.role(*p), "Healer" | "Support")) {
            let mut last: Option<Tick> = None;
            for d in clash.damage.iter().map(|k| &rec.damage[*k]).filter(|d| d.player == by && d.victim_player == whom) {
                let t = d.tick;
                if far(rec.hero(by, t).at, rec.hero(whom, t).at) > DIVE || last.replace(t).is_some_and(|l| t < l + ticks(4.0)) { continue }
                // it has come from farther away, a second or two before
                let begun = t.saturating_sub(ticks(2.0)).max(rec.first);
                if (begun..t).all(|x| far(rec.hero(by, x).at, rec.hero(whom, x).at) <= DIVE + 2.0) { continue }
                // it came, and not the other to it
                let (a, b, x, y) = (rec.hero(by, begun).at, rec.hero(whom, begun).at, rec.hero(by, t).at, rec.hero(whom, t).at);
                if far(a, b) - far(x, b) <= far(a, b) - far(a, y) { continue }
                let others = |team: Option<u8>, not: u8| middle(&clash.players.iter().copied().filter(|p| rec.team(*p) == team && *p != not && rec.hero(*p, begun).alive).map(|p| rec.hero(p, begun).at).collect::<Vec<_>>());
                let (enemy, own) = (others(rec.team(by), by), others(rec.team(whom), whom).unwrap_or(rec.hero(whom, begun).at));
                // where the others of its side were is the front; it came from there, from aside or from behind: three equal parts of the half turn
                let from = enemy.map_or(Way::Front, |enemy| {
                    let front = [enemy[0] - own[0], enemy[1] - own[1]];
                    let (me, at) = (rec.hero(by, t).at, rec.hero(whom, t).at);
                    let came = [me[0] - at[0], me[1] - at[1]];
                    let turn = (front[0] * came[1] - front[1] * came[0]).atan2(front[0] * came[0] + front[1] * came[1]).to_degrees().abs();
                    if turn <= 60.0 { Way::Front } else if turn <= 120.0 { Way::Side } else { Way::Behind }
                });
                let mut path: Vec<[f32; 2]> = Vec::new();
                for x in (t.saturating_sub(ticks(3.0)).max(rec.first)..=t).step_by(4) { let h = rec.hero(by, x); if h.alive && path.last() != Some(&short(h.at)) { path.push(short(h.at)) } }
                out.push(Dive { at: t, by, whom, from, path, killed: clash.deaths.iter().any(|x| x.1 == whom && (t..=t + ticks(5.0)).contains(&x.0)) });
            }
        }
    }
    out.sort_by_key(|d| (d.at, d.by, d.whom));
    out
}
fn fall(c: &Context, clash: &Clash, at: Tick, whom: PlayerId, people: &[Person]) -> Fall {
    let rec = c.rec;
    let team = rec.team(whom);
    let place = rec.hero(whom, at.saturating_sub(1).max(rec.first)).at;
    let from = at.saturating_sub(ticks(5.0));
    let (mut by, mut all) = (BTreeMap::<u8, f32>::new(), 0.0);
    for d in rec.damage[rec.damage.partition_point(|d| d.tick < from)..].iter().take_while(|d| d.tick <= at).filter(|d| d.hero && d.victim_player == whom && rec.team(d.player) != team) { let sum = d.amount + d.absorbed; *by.entry(d.player).or_default() += sum; all += sum }
    let mut by: Vec<(u8, f32)> = by.into_iter().map(|(p, v)| (p, (v / all.max(1.0) * 100.0).round() / 100.0)).collect();
    by.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    // two seconds before it could still have been otherwise
    let then = at.saturating_sub(ticks(2.0)).max(rec.first);
    let me = rec.hero(whom, then).at;
    let mut why = Vec::new();
    let count = |t: Option<u8>| (1..=10u8).filter(|p| rec.team(*p) == t && rec.hero(*p, then).alive && far(rec.hero(*p, then).at, me) <= c.set.around).count();
    let (own, enemies) = (count(team), count(team.map(|t| 1 - t)));
    if enemies > own { why.push(format!("рядом {own} против {enemies}")) }
    let hitters = by.iter().filter(|x| index(x.0).is_some()).count();
    if hitters >= 3 { why.push(if hitters >= 5 { "била вся команда врага".to_owned() } else { format!("били {hitters} врага") }) }
    let held: Tick = { let mut all: Vec<(Tick, Tick)> = rec.control.iter().filter(|e| e.target == whom && e.end > from && e.start < at).map(|e| (e.start.max(from), e.end.min(at))).collect(); all.sort_unstable(); let (mut sum, mut until) = (0, from); for (a, b) in all { sum += b.saturating_sub(a.max(until)); until = until.max(b) } sum };
    if held >= SECOND / 2 { why.push(format!("{:.1} с в контроле", seconds(held)).replace('.', ",")) }
    // its healer
    for healer in people.iter().filter(|p| Some(p.team - 1) == team && p.place != whom) {
        let Some(reach) = healer.heals else { continue };
        let h = rec.hero(healer.place, then);
        let apart = far(h.at, me);
        if !h.alive { why.push(format!("хилера уже нет ({})", healer.hero)) }
        else if apart > reach + healer.body + people[whom as usize - 1].body { why.push(if apart > NEAR { format!("хилер далеко ({}, в {apart:.0} клетках)", healer.hero) } else { format!("вне досягаемости хилера ({}): {apart:.0} при дальности {reach:.0}", healer.hero) }) }
        else if rec.control.iter().any(|e| e.target == healer.place && e.start <= then && e.end >= at) { why.push(format!("хилер в контроле ({})", healer.hero)) }
    }
    // whom its side did not see three seconds before
    let hidden: Vec<&str> = by.iter().take(3).filter(|x| index(x.0).is_some() && x.1 >= 0.15 && far(rec.hero(x.0, then).at, me) <= NEAR && !rec.sees_hero(x.0, at.saturating_sub(ticks(3.0)).max(rec.first))).map(|x| c.name(x.0)).collect();
    if !hidden.is_empty() { why.push(format!("не видели, что рядом {}", hidden.join(", "))) }
    if let Some((since, ability)) = rec.heroic(whom) { if since <= from && rec.heroic_ready(whom, ability, then) && rec.heroic_ready(whom, ability, at.saturating_sub(1)) { why.push("своя героическая осталась ненажатой".into()) } }
    let _ = clash;
    Fall { at, whom, place: short(place), by, why }
}
/// Tank, healer and shooter: who holds the line, who keeps it alive, whom it is all for.
fn lines(c: &Context, clash: &Clash, people: &[Person]) -> Vec<Line> {
    let rec = c.rec;
    let mut out = Vec::new();
    for team in 0..2u8 {
        let of = |roles: &[&str]| -> Vec<u8> { clash.of(rec, team).into_iter().filter(|p| roles.contains(&rec.role(*p))).collect() };
        let (tanks, healers, shooters) = (of(&["Tank"]), of(&["Healer", "Support"]), of(&["RangedAssassin"]));
        let pairs = healers.iter().flat_map(|h| shooters.iter().chain(&tanks).map(move |x| (*h, *x))).chain(tanks.iter().flat_map(|t| shooters.iter().map(move |x| (*t, *x))));
        for (a, b) in pairs {
            let apart = (clash.from..=clash.until).step_by(EVERY as usize).map(|t| { let (x, y) = (rec.hero(a, t), rec.hero(b, t)); if x.alive && y.alive { cut(far(x.at, y.at)) } else { -1.0 } }).collect();
            let own = &people[a as usize - 1];
            out.push(Line { team: team + 1, a, b, far: apart, reach: own.heals.map(|r| r + own.body + people[b as usize - 1].body) });
        }
    }
    out
}
fn said(c: &Context, b: &Bout) -> Vec<(u8, String)> {
    let rec = c.rec;
    let side = |t: u8| if t == 1 { "Синие" } else { "Красные" };
    let team = |p: u8| rec.team(p).map_or(0, |t| t + 1);
    let names = |all: &[u8]| all.iter().map(|p| c.name(*p)).collect::<Vec<_>>().join(", ");
    let mut out = Vec::new();
    if let Some(f) = b.falls.first() {
        let after = seconds(f.at.saturating_sub(b.from));
        out.push((team(f.whom), format!("Первая смерть: {}, {:.0} с от начала{}", c.name(f.whom), after.max(1.0), if f.why.is_empty() { String::new() } else { format!(". Причины: {}", f.why.iter().take(3).cloned().collect::<Vec<_>>().join("; ")) })));
    }
    if b.large {
        let there = [b.there[0].len(), b.there[1].len()];
        if there[0] != there[1] { let less = if there[0] < there[1] { 0 } else { 1 }; let away: Vec<u8> = b.away.iter().copied().filter(|p| team(*p) == less + 1).collect(); out.push((less + 1, format!("{} были в меньшинстве, {} на {}. Не хватало: {}", side(less + 1), there[less as usize], there[1 - less as usize], names(&away)))) }
        if let [Some(x), Some(y)] = b.focused { if (x - y).abs() >= 10.0 { let (best, other) = if x > y { (1, 2) } else { (2, 1) }; out.push((best, format!("{} лучше держали фокус: {:.0} % урона в одну цель, {} {:.0} %", side(best), x.max(y), side(other).to_lowercase(), x.min(y)))) } }
    }
    for from in [Way::Behind, Way::Side] {
        if let Some(d) = b.dives.iter().filter(|d| d.from == from).max_by_key(|d| (d.killed, std::cmp::Reverse(d.at))) {
            out.push((team(d.by), format!("Заход {}: {} → {}{}", if from == Way::Behind { "с тыла" } else { "с фланга" }, c.name(d.by), c.name(d.whom), if d.killed { ", с убийством" } else { "" })));
            break;
        }
    }
    // a line that came apart: the healer could not reach the shooter most of the time
    for l in b.lines.iter().filter(|l| rec.role(l.b) == "RangedAssassin") {
        let Some(reach) = l.reach else { continue };
        let alive: Vec<f32> = l.far.iter().copied().filter(|v| *v >= 0.0).collect();
        let away = alive.iter().filter(|v| **v > reach).count();
        if alive.len() >= 6 && 2 * away > alive.len() { out.push((l.team, format!("{} вне досягаемости хилера ({}) {:.0} % боя", c.name(l.b), c.name(l.a), 100.0 * away as f32 / alive.len() as f32))) }
    }
    if b.large { for t in 1..=2u8 { let kept: Vec<u8> = b.kept.iter().copied().filter(|p| team(*p) == t).collect(); if !kept.is_empty() && b.winner != t { out.push((t, format!("{} не использовали готовые героические: {}", side(t), names(&kept)))) } } }
    out
}
/// The fights in words, for trials.
pub fn told(h: &Holo, report: &Report) -> String {
    let name = |p: u8| h.people.get((p as usize).wrapping_sub(1)).map_or("?", |x| x.hero.as_str());
    h.bouts.iter().map(|b| {
        let mut s = format!("{}-{} {} {:?} deaths {:?} winner {} focus {:?} dives {} focus spans {} kept {:?}\n", clock(b.from, h.gates), clock(b.until, h.gates), if b.large { "TEAMFIGHT" } else { "skirmish" }, b.at, b.deaths, b.winner, b.focused, b.dives.len(), b.focus.len(), b.kept);
        for (t, w) in &b.said { s += &format!("   [{t}] {w}\n") }
        for d in &b.dives { s += &format!("   dive {} {} -> {} {:?}{}\n", clock(d.at, h.gates), name(d.by), name(d.whom), d.from, if d.killed { " kill" } else { "" }) }
        for f in b.focus.iter().filter(|f| f.until - f.from >= 2 * SECOND) { s += &format!("   focus {} {:.1}s team {} -> {} by {:?} {:.0}%\n", clock(f.from, h.gates), seconds(f.until - f.from), f.team, name(f.target), f.by, 100.0 * f.share) }
        for f in &b.falls { s += &format!("   fall {} {} by {:?}: {}\n", clock(f.at, h.gates), name(f.whom), f.by, f.why.join("; ")) }
        s
    }).collect::<String>() + &h.land.as_ref().map_or(String::new(), |l| told_of_the_land(l, h.gates)) + &format!("{} casts ({} shots, {} hit), {} holds, {} lost globes, {} towers, map {}\n", h.casts.len(), h.casts.iter().filter(|c| c.shot).count(), h.casts.iter().filter(|c| c.shot && !c.hits.is_empty()).count(), h.holds.len(), h.lost.len(), h.towers.len(), report.map)
}
fn told_of_the_land(l: &crate::land::Land, gates: u32) -> String {
    let mut s = String::new();
    for (k, w) in l.lanes.iter().enumerate() {
        let all = |t: u8, taken: bool| l.orbs.iter().filter(|o| o.lane as usize == k && o.team == t && (o.by != 0) == taken).map(|o| o.xp).sum::<f32>();
        s += &format!("{}: {} s of {} with two waves; experience taken {:.0} / {:.0}, left {:.0} / {:.0}\n", w.name, w.shares.iter().filter(|v| **v >= 0).count(), w.shares.len(), all(1, true), all(2, true), all(1, false), all(2, false));
    }
    for f in &l.freezes { s += &format!("freeze {}-{} team {} lane {}: the others lost {:.0} of {:.0}\n", clock(f.from, gates), clock(f.until, gates), f.team, f.lane, f.lost, f.all) }
    for c in &l.camps { s += &format!("camp {:?} {:?} there {:?} taken {:?}\n", c.kind, c.place, c.there.iter().map(|t| t.map(|t| clock(t, gates))).collect::<Vec<_>>(), c.taken.iter().map(|t| (clock(t.0, gates), t.1)).collect::<Vec<_>>()) }
    s + &format!("map events ({}) {:?}\n", if l.begins { "begin" } else { "end" }, l.goals.iter().map(|g| clock(*g, gates)).collect::<Vec<_>>())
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
