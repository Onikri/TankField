//! decisions STREAM.hsim --replay FILE.StormReplay --out OUT.jsonl [--number N] : what the ten decided in a match, one line each: the situation as
//! their own side could know it, what was chosen, what came of it in 10 and 30 seconds. No names, no account numbers, no path of the replay.
//!
//! kind   go      a hero left one thing for another: lane, camp, event of the map, siege, fight, base
//!        meet    enemies came into view: it struck, went back or stayed
//!        leave   it broke off a fight alive
//!        danger  it lost life fast or was on the brink; whether it lived and what it did
//!        death   the last ten seconds
//!        save    a dash, a shield, a heal of its own under threat
//!        home    back to the base, by the stone or on foot
//!        combo   abilities one after another
//!        camp    a side took a camp
//!        goal    an event of the map: how many of each side came, or gave it up
//!        ping    a mark for the allies and who came
//!        match   what the match was, and how every hero spent its time
//!
//! --guards FILE: {behavior: [shield, armor, invulnerable, unstoppable, protected]} from the game's data; without it only dashes and heals are known.
//! A match nobody recorded, played by the computer's heroes: --map TITLE instead of --replay (no marks then, and nobody has won before a core falls).
//! --by-engine: what the hero was told to do is taken from its orders in the engine and not from the player's clicks, and a press from the cooldown alone.
//! It is so without a replay; with one it puts people and the computer to the same measure. --minutes N: only so much after the gates.
//! What is counted as what (`RULES`) is a definition of this program, not something the game says; it stands in the `match` line.
use replay_analytics::{context::*, land::*, lived::without_replay, model::*, recording::*, source::*, telemetry::*};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

const RULES: [(&str, f32); 18] = [
    ("pause_s", 6.0),       // the same pause that ends a fight in context.rs
    ("again_s", 8.0),       // enemies out of view for so long: the next time is a new meeting
    ("choose_s", 4.0),      // in this time after a meeting the hero has chosen
    ("away_cells", 4.0),    // so much further from the nearest enemy: went back
    ("burst_share", 0.35),  // of its life lost within burst_s: danger
    ("burst_s", 4.0),
    ("brink_share", 0.3),   // the same as Settings::brink is for heals: danger under blows
    ("calm_s", 4.0),        // no blow of an enemy hero for so long: the danger is over
    ("combo_gap_s", 1.5),
    ("save_share", 0.05),   // of its life healed by itself
    ("half_life", 0.5), ("need_share", 0.2), // with less life than that, or so much of it lost within burst_s: it needed the heal
    ("dash_cells", 1.0),    // a dash is a rescue when it ends so much further from the nearest enemy
    ("base_cells", 20.0),   // as in f_tempo.rs
    ("home_cells", 40.0),   // a way home on foot begins at least so far from the hall; nearer is a fight at the own base
    ("stay_s", 3.0),        // shorter than this is no occupation
    ("goal_after_s", 60.0), // how long one may still come to an event of the map
    ("goal_before_s", 40.0),// a map that tells only the end: so long before it
];
fn rule(name: &str) -> f32 { RULES.iter().find(|r| r.0 == name).map_or(0.0, |r| r.1) }
fn r1(v: f32) -> f64 { (v as f64 * 10.0).round() / 10.0 + 0.0 }
fn r2(v: f32) -> f64 { (v as f64 * 100.0).round() / 100.0 + 0.0 }
fn share(a: f32, b: f32) -> f64 { if b > 0.0 { r2(a / b) } else { 0.0 } }

/// An event of the map: from when to when, where, and whether the replay itself says when it began.
struct Goal { from: Tick, until: Tick, places: Vec<[f32; 2]>, told: bool }

/// The enemies' blows and controls on a hero and its own on them.
#[derive(Clone, Copy)]
struct Blow { at: Tick, other: PlayerId, dealt: bool, life: f32 }

/// A behavior that protects its bearer was put on a hero: when, on whom, by whom, which, how the game's data class it.
struct Guard { at: Tick, on: PlayerId, by: PlayerId, name: String, kinds: Vec<String> }
/// The recording, and besides it what it does not keep: the protecting behaviors (`kinds`: by the categories of the game's own data).
struct Ear<'a> { rec: Recording<'a>, kinds: HashMap<String, Vec<String>>, guards: Vec<Guard>, owners: Vec<(Tick, u32, u8)>, owned: HashMap<u32, u8> }
impl TelemetrySink for Ear<'_> {
    fn on_tick_start(&mut self, tick: Tick, world: &WorldState) { self.rec.on_tick_start(tick, world) }
    fn on_command(&mut self, tick: Tick, player: PlayerId, cmd: &GameCommand) { if self.rec.clicked || !matches!(cmd.input, Input::Order { .. }) { self.rec.on_command(tick, player, cmd) } }
    fn on_damage(&mut self, e: &DamageEvent) { self.rec.on_damage(e) }
    fn on_heal(&mut self, e: &HealEvent) { self.rec.on_heal(e) }
    fn on_cc_applied(&mut self, e: &CrowdControlEvent) { self.rec.on_cc_applied(e) }
    fn on_xp_orb_expired(&mut self, e: &XpExpiredEvent) { self.rec.on_xp_orb_expired(e) }
    fn on_talent_effect(&mut self, e: &TalentAttributionEvent) { self.rec.on_talent_effect(e) }
    fn on_tick_end(&mut self, tick: Tick, world: &WorldState) {
        if !self.rec.clicked {
            for (unit, change) in world.changes {
                let (Change::Orders, Some(k)) = (change, world.heroes.iter().position(|h| h.here && h.tag == *unit)) else { continue };
                let Some(o) = world.facts.units.get(unit).and_then(|f| f.orders.first().copied()) else { continue };
                // the right button on the ground is a walk and has no ability in a replay
                let ability = world.facts.abilities.get(o.ability as usize).filter(|a| *a != "move").map(|_| (o.ability, o.command));
                self.rec.on_command(tick, k as u8 + 1, &GameCommand { input: Input::Order { ability, point: order_point(&Some(o)), unit: (o.flags & 0x20 != 0).then_some(o.target) } });
            }
        }
        // the beacons change hands (told by the tracker where there is a replay)
        for r in world.units.iter().filter(|r| world.types.get(&r.type_id).is_some_and(|k| k.ends_with("Beacon"))) { if self.owned.insert(r.tag, r.player).is_some_and(|o| o != r.player) { self.owners.push((tick, r.tag, r.player)) } }
        for (unit, change) in world.changes {
            let (Change::Buff { serial, new: true }, Some(k)) = (change, world.heroes.iter().position(|h| h.here && h.tag == *unit)) else { continue };
            let Some(buff) = world.facts.units.get(unit).and_then(|f| f.buffs.get(serial)) else { continue };
            let Some(name) = world.facts.names.get(buff.name as usize) else { continue };
            if let Some(kinds) = self.kinds.get(name.strip_prefix("Behavior/").unwrap_or(name)) { self.guards.push(Guard { at: tick, on: k as u8 + 1, by: buff.caster, name: name.clone(), kinds: kinds.clone() }) }
        }
        self.rec.on_tick_end(tick, world)
    }
}

struct Match<'a> {
    c: &'a Context<'a>, rec: &'a Recording<'a>, land: Land, goals: Vec<Goal>, model: Model, story: Story,
    kinds: HashMap<u32, &'a Born>, blows: Vec<Vec<Blow>>, pings: Vec<(Tick, PlayerId, [f32; 2], u64)>, guards: Vec<Guard>, number: u32,
}
impl<'a> Match<'a> {
    fn has(&self, kind: &str, what: &str) -> bool { self.rec.source.catalog.units.get(kind).is_some_and(|k| k.has(what)) }
    fn side(&self, p: PlayerId) -> u8 { self.rec.team(p).unwrap_or(0) }
    fn foes(&self, p: PlayerId) -> impl Iterator<Item = PlayerId> + '_ { self.rec.of_team(1 - self.side(p)) }
    fn clock(&self, t: Tick) -> String { let s = t.saturating_sub(self.rec.gates()) / SECOND; format!("{}:{:02}", s / 60, s % 60) }
    /// The nearest enemy the hero's side sees.
    fn nearest(&self, p: PlayerId, t: Tick) -> Option<(PlayerId, f32)> {
        let me = self.rec.hero(p, t).at;
        self.foes(p).filter(|e| { let h = self.rec.hero(*e, t); h.alive && h.seen }).map(|e| (e, far(me, self.rec.hero(e, t).at))).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    fn chance(&self, side: u8, t: Tick) -> f64 {
        let t = t.min(self.rec.end() - 1);
        let first = self.model.chance(&self.story.features(t, Some((self.rec.xp(0, t) as f64, self.rec.xp(1, t) as f64))));
        (if side == 0 { first } else { 1.0 - first } * 1000.0).round() / 1000.0
    }
    /// Whether it fell in that time, by the game's own word: Leoric, Tyrael and a Viking fall and the stream still shows a living unit.
    fn fell(&self, p: PlayerId, after: Tick, until: Tick) -> Option<[f32; 2]> { self.rec.deaths().find(|d| d.1 == p && after < d.0 && d.0 <= until).map(|d| d.3) }
    fn towns(&self, side: u8, t: Tick) -> usize { self.rec.structures.iter().filter(|s| s.team == side && s.came < 100 && s.stands(t)).count() }
    fn goal_at(&self, t: Tick) -> Option<&Goal> { self.goals.iter().find(|g| g.from <= t && t <= g.until) }
    /// Of the abilities on the hero's own keys: ready, all; and the ultimate, when it has one.
    fn ready(&self, p: PlayerId, t: Tick) -> (usize, usize, Option<bool>) {
        let (mut on, mut all) = (0, 0);
        for ((who, a), _) in self.rec.ready.range((p, 0)..(p + 1, 0)) {
            debug_assert_eq!(*who, p);
            if !matches!(self.rec.source.catalog.abilities[*a].slot.as_str(), "Ability1" | "Ability2" | "Ability3") { continue }
            all += 1;
            on += self.rec.heroic_ready(p, *a, t) as usize;
        }
        (on, all, self.rec.heroic(p).filter(|h| h.0 <= t).map(|h| self.rec.heroic_ready(p, h.1, t)))
    }
    /// What the hero's side could know at that moment.
    fn situation(&self, p: PlayerId, t: Tick) -> Value {
        let (rec, side) = (self.rec, self.side(p));
        let h = rec.hero(p, t);
        let view = self.c.sight(p);
        let near = |who: PlayerId| far(rec.hero(who, t).at, h.at) <= view;
        let ours = rec.of_team(side).filter(|a| *a != p && rec.hero(*a, t).alive && near(*a)).count();
        let (mut seen, mut hidden, mut longest) = (0, 0, 0);
        for e in self.foes(p) {
            let s = rec.hero(e, t);
            if !s.alive { continue }
            if s.seen { seen += near(e) as usize } else {
                hidden += 1;
                let mut k = t;
                while k > rec.gates() && !rec.hero(e, k).seen { k -= SECOND.min(k) }
                longest = longest.max(t - k);
            }
        }
        let (on, all, heroic) = self.ready(p, t);
        let living = |s: u8| rec.of_team(s).filter(|a| rec.hero(*a, t).alive).count();
        let level = |s: u8| rec.of_team(s).map(|a| rec.hero(a, t).level).max().unwrap_or(0);
        // from the own end of a lane (0) to the enemy's (1)
        let lanes: Vec<Value> = (0..self.land.lanes.len()).map(|l| { let k = (t.saturating_sub(self.land.first) / SECOND) as usize; match self.land.lanes[l].shares.get(k) { Some(s) if *s >= 0 => { let s = *s as f32 / 1000.0; json!(r2(if side == 0 { s } else { 1.0 - s })) } _ => Value::Null } }).collect();
        let camps = self.land.camps.iter().filter(|c| c.stands(t as f32)).count();
        let goal = self.goal_at(t).map(|g| json!({ "on": true, "far": r1(g.places.iter().map(|q| far(*q, h.at)).fold(f32::MAX, f32::min)) }))
            .or_else(|| self.goals.iter().find(|g| g.from > t).map(|g| json!({ "on": false, "in_s": (g.from - t) / SECOND })));
        json!({ "life": share(h.life, h.life_max), "mana": if h.energy_max > 0.0 { json!(share(h.energy, h.energy_max)) } else { Value::Null },
            "ready": [on, all], "heroic": heroic, "near": [ours + 1, seen], "hidden": hidden, "hidden_s": longest / SECOND, "alive": [living(side), living(1 - side)], "level": [level(side), level(1 - side)],
            "enemy_half": rec.beyond(side, h.at), "lanes": lanes, "camps": camps, "goal": goal, "buildings": [self.towns(side, t), self.towns(1 - side, t)], "chance": self.chance(side, t) })
    }
    /// What came of it for the side in 10 and 30 seconds; `p`: and for this hero.
    fn after(&self, side: u8, p: Option<PlayerId>, t: Tick) -> Value {
        let rec = self.rec;
        let one = |s: f32| {
            let until = (t + ticks(s)).min(rec.end() - 1);
            let fell = |k: u8| rec.deaths().filter(|d| t < d.0 && d.0 <= until && rec.team(d.1) == Some(k)).count();
            let xp = (rec.xp(side, until) - rec.xp(1 - side, until)) - (rec.xp(side, t) - rec.xp(1 - side, t));
            let mut v = json!({ "fell": [fell(side), fell(1 - side)], "xp": xp.round(), "buildings": [self.towns(side, t).saturating_sub(self.towns(side, until)), self.towns(1 - side, t).saturating_sub(self.towns(1 - side, until))], "chance": r2((self.chance(side, until) - self.chance(side, t)) as f32) });
            if let Some(p) = p { let h = rec.hero(p, until); v["alive"] = json!(h.alive); v["life"] = json!(share(h.life, h.life_max)); }
            v
        };
        json!({ "10": one(10.0), "30": one(30.0) })
    }
    fn line(&self, kind: &str, t: Tick, p: PlayerId, choice: Value) -> Value {
        json!({ "m": self.number, "kind": kind, "loop": t, "clock": self.clock(t), "p": p, "side": self.side(p), "hero": self.c.hero(p).unit, "role": self.rec.role(p), "at": [r1(self.rec.hero(p, t).at[0]), r1(self.rec.hero(p, t).at[1])],
            "sit": self.situation(p, t), "choice": choice, "after": self.after(self.side(p), Some(p), t) })
    }
    fn blows_in(&self, p: PlayerId, from: Tick, until: Tick) -> impl Iterator<Item = &Blow> { let all = &self.blows[p as usize - 1]; all[all.partition_point(|b| b.at < from)..].iter().take_while(move |b| b.at <= until) }
    fn uses_in(&self, p: PlayerId, from: Tick, until: Tick) -> impl Iterator<Item = &Use> { self.rec.uses.iter().filter(move |u| u.player == p && from <= u.at && u.at <= until && OWN.contains(&self.rec.ability(u).slot.as_str())) }

    // ------------------------------------------------------------ what each hero does, second by second

    /// The occupation of every hero in every second from the gates on, and whether it was at it in that very second
    /// (an occupation also covers the pauses in it, and those are not counted when the way to another begins).
    fn doing(&self) -> (Vec<Vec<String>>, Vec<Vec<bool>>) {
        let rec = self.rec;
        let seconds = ((rec.end() - rec.gates()) / SECOND) as usize;
        let around = ticks(3.0);
        // whom of the map's own a hero struck, and when
        let mut struck: Vec<Vec<(Tick, &str, usize)>> = vec![Vec::new(); 10];
        let fell: Vec<(usize, [f32; 2])> = rec.source.game.units.iter().filter_map(|u| Some((rec.lane(u.tag)?, u.gone?.1))).collect();
        for d in rec.damage.iter().filter(|d| !d.hero && d.amount + d.absorbed > 0.0) {
            let (Some(k), Some(u)) = (index(d.player), self.kinds.get(&d.victim)) else { continue };
            let what = if self.has(&u.kind, "MapCreature") { "goal" } else if self.has(&u.kind, "MapBoss") && self.has(&u.kind, "Creep") { "boss" } else if self.has(&u.kind, "Creep") { "camp" }
                else if self.has(&u.kind, "Structure") && matches!(u.player, 11 | 12) { "siege" } else if self.has(&u.kind, "Minion") || self.has(&u.kind, "Merc") { "minion" } else { continue };
            // the mercenaries a side has won walk a lane as well, but no wave tells which: the one whose minions fell nearest to here
            let lane = rec.lane(d.victim).or_else(|| if what == "minion" { let h = rec.hero(d.player, d.tick).at; fell.iter().map(|f| (f.0, far(f.1, h))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|f| f.0) } else { None });
            struck[k].push((d.tick, what, lane.unwrap_or(usize::MAX)));
        }
        let mut globes: Vec<Vec<(Tick, usize)>> = vec![Vec::new(); 10];
        for g in &self.c.globes { if let Some((t, p)) = g.taken { if let Some(k) = index(p) { globes[k].push((t, g.lane.unwrap_or(usize::MAX))) } } }
        globes.iter_mut().for_each(|g| g.sort_unstable());
        (1..=10u8).map(|p| {
            let (k, side) = (p as usize - 1, self.side(p));
            let base = rec.base(side);
            let hit = |t: Tick, what: &str| { let a = &struck[k]; a[a.partition_point(|s| s.0 + around < t)..].iter().take_while(|s| s.0 <= t + around).any(|s| s.1 == what) };
            let mut all: Vec<String> = (0..seconds).map(|s| {
                let t = rec.gates() + s as u32 * SECOND;
                let h = rec.hero(p, t);
                if !h.here || !h.alive { return "dead".into() }
                if far(h.at, base) <= rule("base_cells") { return "base".into() }
                if self.c.in_clash(p, t).is_some() && self.blows_in(p, t.saturating_sub(ticks(rule("pause_s"))), t + ticks(rule("pause_s"))).next().is_some() { return "fight".into() }
                if hit(t, "boss") { return "boss".into() }
                if hit(t, "camp") { return "camp".into() }
                // who only rides by is not there: in six seconds it gets further than it sees
                let stays = { let (a, b) = (rec.hero(p, t.saturating_sub(around).max(rec.gates())), rec.hero(p, (t + around).min(rec.end() - 1))); !a.alive || !b.alive || far(a.at, b.at) <= self.c.sight(p) };
                if hit(t, "goal") || stays && self.goal_at(t).is_some_and(|g| g.places.iter().any(|q| far(*q, h.at) <= self.c.sight(p))) { return "goal".into() }
                if hit(t, "siege") { return "siege".into() }
                let front = (0..self.land.lanes.len()).filter_map(|l| Some((l, far(self.land.meets(l, t as f32)?, h.at)))).min_by(|a, b| a.1.total_cmp(&b.1));
                let near = front.filter(|f| stays && f.1 <= self.c.sight(p));
                let soaks = globes[k][globes[k].partition_point(|g| g.0 + around < t)..].iter().take_while(|g| g.0 <= t + around).map(|g| g.1).find(|l| *l != usize::MAX);
                let minion = struck[k][struck[k].partition_point(|s| s.0 + around < t)..].iter().take_while(|s| s.0 <= t + around).filter(|s| s.1 == "minion").map(|s| s.2).find(|l| *l != usize::MAX);
                if let Some(l) = minion.or(soaks).or(near.map(|f| f.0)) { return format!("lane{}", l + 1) }
                if far(rec.hero(p, t + SECOND).at, h.at) >= 2.0 { "road".into() } else { "wait".into() }
            }).collect();
            // what is shorter than an occupation belongs to the one before it
            let mut from = 0;
            while from < all.len() {
                let until = (from..all.len()).find(|s| all[*s] != all[from]).unwrap_or(all.len());
                if from > 0 && until - from < rule("stay_s") as usize && all[from] != "dead" && all[from - 1] != "dead" { let before = all[from - 1].clone(); all[from..until].fill(before) }
                from = until;
            }
            let at_it = all.iter().enumerate().map(|(s, what)| {
                let t = rec.gates() + s as u32 * SECOND;
                let now = |f: &dyn Fn(&(Tick, &str, usize)) -> bool| { let a = &struck[k]; a[a.partition_point(|x| x.0 < t)..].iter().take_while(|x| x.0 < t + SECOND).any(f) };
                let h = rec.hero(p, t);
                match what.as_str() {
                    "fight" => self.blows_in(p, t, t + SECOND - 1).next().is_some(),
                    "goal" => now(&|x| x.1 == "goal") || self.goal_at(t).is_some_and(|g| g.places.iter().any(|q| far(*q, h.at) <= self.c.sight(p))),
                    "boss" | "camp" | "siege" => now(&|x| x.1 == what),
                    w if w.starts_with("lane") => { let l = w[4..].parse::<usize>().unwrap_or(0).wrapping_sub(1); now(&|x| x.1 == "minion" && x.2 == l) || globes[k].iter().any(|g| t <= g.0 && g.0 < t + SECOND && g.1 == l) || self.land.meets(l, t as f32).is_some_and(|m| far(m, h.at) <= self.c.sight(p)) }
                    _ => true,
                }
            }).collect::<Vec<bool>>();
            (all, at_it)
        }).unzip()
    }
    fn goes(&self, doing: &[Vec<String>], at_it: &[Vec<bool>], out: &mut Vec<Value>) {
        for p in 1..=10u8 {
            let all = &doing[p as usize - 1];
            let mut spans: Vec<(usize, usize, &str)> = Vec::new();
            for (s, what) in all.iter().enumerate() { match spans.last_mut() { Some(l) if l.2 == what => l.1 = s + 1, _ => spans.push((s, s + 1, what)) } }
            let mut was: Option<(usize, &str)> = None; // when it ended, what it was
            for (from, until, what) in &spans {
                if *what == "dead" { was = None; continue }
                if matches!(*what, "road" | "wait") { continue }
                // from the first to the last second of really being at it
                let real = &at_it[p as usize - 1][*from..*until];
                let (first, past) = (from + real.iter().position(|x| *x).unwrap_or(0), from + real.iter().rposition(|x| *x).map_or(real.len(), |x| x + 1));
                if let Some((left, before)) = was.filter(|w| w.1 != *what || first - w.0 > rule("again_s") as usize) {
                    let (t, there) = (self.rec.gates() + left as u32 * SECOND, self.rec.gates() + first as u32 * SECOND);
                    let place = self.rec.hero(p, there).at;
                    // who of its side was there already
                    let with = self.rec.of_team(self.side(p)).filter(|a| *a != p && self.rec.hero(*a, there).alive && far(self.rec.hero(*a, there).at, place) <= self.c.sight(p)).count();
                    out.push(self.line("go", t, p, json!({ "from": before, "to": what, "road_s": first - left, "stays_s": past - first, "cells": r1(far(self.rec.hero(p, t).at, place)), "with": with })));
                }
                was = Some((past, what));
            }
        }
    }

    // ------------------------------------------------------------ fights

    fn meets(&self, out: &mut Vec<Value>) {
        let rec = self.rec;
        for p in 1..=10u8 {
            let view = self.c.sight(p);
            let (mut last, mut t) = (None::<Tick>, rec.gates());
            while t + ticks(rule("pause_s")) < rec.end() {
                let h = rec.hero(p, t);
                let foe = if h.alive { self.nearest(p, t).filter(|n| n.1 <= view) } else { None };
                let Some((e, gap)) = foe else { t += 4; continue };
                let fresh = last.is_none_or(|l| t > l + ticks(rule("again_s")));
                last = Some(t);
                if !fresh || self.blows_in(p, t.saturating_sub(ticks(rule("pause_s"))), t).next().is_some() { t += 4; continue }
                let until = t + ticks(rule("choose_s"));
                let first = self.blows_in(p, t, t + ticks(rule("pause_s"))).next();
                // where it went by itself, not where the enemy went
                let (a, b, foe_at) = (h.at, rec.hero(p, until).at, rec.hero(e, t).at);
                let gone = far(b, foe_at) - far(a, foe_at);
                let (did, detail) = match first {
                    Some(b) => (if b.dealt { "struck" } else { "was struck" }, json!((b.at - t) as f32 / SECOND as f32)),
                    None if gone >= rule("away_cells") => ("back", json!(r1(gone))),
                    None if gone <= -rule("away_cells") => ("nearer", json!(r1(gone))),
                    None => ("stayed", json!(r1(gone))),
                };
                let answer = self.c.answer(p, t, until, Some(e)).map(|x| (x.0 - t) as f32 / SECOND as f32);
                out.push(self.line("meet", t, p, json!({ "did": did, "detail": detail, "gap": r1(gap), "foe": self.c.hero(e).unit, "answer_s": answer })));
                t += 4;
            }
        }
    }
    fn leaves(&self, out: &mut Vec<Value>) {
        let (rec, pause) = (self.rec, ticks(rule("pause_s")));
        for p in 1..=10u8 {
            let all = &self.blows[p as usize - 1];
            let mut from = 0;
            for k in 0..all.len() {
                if all.get(k + 1).is_some_and(|n| n.at <= all[k].at + pause) { continue }
                let (first, last, begun) = (all[from], all[k], from);
                from = k + 1;
                let (t, end) = (last.at, last.at + ticks(rule("choose_s")));
                if end + 1 >= rec.end() || !rec.hero(p, end).alive || self.fell(p, first.at, end).is_some() || last.at < first.at + SECOND { continue }
                let own = rec.of_team(self.side(p)).filter(|a| rec.hero(*a, end).alive).count();
                // the enemies of this fight: who struck it, whom it struck, who was in its sight at the last blow
                let in_it: BTreeSet<PlayerId> = all[begun..=k].iter().map(|b| b.other).filter(|e| self.foes(p).any(|f| f == *e)).chain(self.foes(p).filter(|e| rec.hero(*e, t).alive && far(rec.hero(*e, t).at, rec.hero(p, t).at) <= self.c.sight(p))).collect();
                // and fell where the hero could see it
                let fell = |since: Tick| in_it.iter().any(|e| self.fell(*e, since, end).is_some_and(|q| (since..=end).any(|x| far(q, rec.hero(p, x).at) <= self.c.sight(p))));
                let fallen = fell(first.at);
                let foe = self.nearest(p, t);
                let gone = foe.map_or(0.0, |(e, _)| far(rec.hero(p, end).at, rec.hero(e, t).at) - far(rec.hero(p, t).at, rec.hero(e, t).at));
                let chased = foe.is_some_and(|(e, d)| rec.hero(e, end).alive && far(rec.hero(e, end).at, rec.hero(p, t).at) - d <= -1.0);
                let just = fell(t.saturating_sub(ticks(rule("choose_s"))).max(first.at));
                let empty = foe.is_none_or(|f| f.1 > self.c.sight(p)) || foe.is_some_and(|f| !rec.hero(f.0, end).alive);
                let did = if just && (empty || self.nearest(p, end).is_none_or(|f| f.1 > self.c.sight(p))) { "won" } else if empty { "they were gone" } else if gone >= rule("away_cells") { "back" } else if gone <= -rule("away_cells") { "after them" } else { "stayed" };
                out.push(self.line("leave", t, p, json!({ "did": did, "gone": r1(gone), "chased": chased, "lasted_s": r1((t - first.at) as f32 / SECOND as f32), "began": if first.dealt { "own" } else { "theirs" }, "life_before": share(rec.hero(p, first.at).life, rec.hero(p, first.at).life_max), "own_alive": own, "enemy_fell": fallen })));
            }
        }
    }
    /// What the hero did against it between two loops: the buttons, the first step away, who healed it.
    fn did(&self, p: PlayerId, from: Tick, until: Tick) -> Value {
        let rec = self.rec;
        let by: BTreeSet<PlayerId> = self.blows_in(p, from.saturating_sub(ticks(2.0)), until).filter(|b| !b.dealt).map(|b| b.other).collect();
        let foe = by.iter().map(|e| rec.hero(*e, from).at).fold(([0.0f32; 2], 0.0f32), |s, a| ([s.0[0] + a[0], s.0[1] + a[1]], s.1 + 1.0));
        let away = (foe.1 > 0.0).then(|| [foe.0[0] / foe.1, foe.0[1] / foe.1]).and_then(|f| {
            rec.commands[rec.commands.partition_point(|x| x.0 < from)..].iter().take_while(|x| x.0 <= until).filter(|x| x.1 == p).find_map(|x| {
                let Input::Order { point: Some(q), .. } = &x.2 else { return None };
                let me = rec.hero(p, x.0).at;
                ((q[0] - me[0]) * (f[0] - me[0]) + (q[1] - me[1]) * (f[1] - me[1]) < 0.0).then(|| r1((x.0 - from) as f32 / SECOND as f32))
            })
        });
        let healed: f32 = rec.heals.iter().filter(|h| h.hero && h.target_player == p && from <= h.tick && h.tick <= until && index(h.player).is_some() && h.player != p).map(|h| h.amount).sum();
        let held: f32 = rec.control.iter().filter(|c| c.target == p && c.end >= from && c.start <= until).map(|c| (c.end.min(until) - c.start.max(from).min(c.end.min(until))) as f32 / SECOND as f32).sum();
        json!({ "used": self.uses_in(p, from, until).map(|u| slot(rec.ability(u))).collect::<Vec<_>>(), "step_away_s": away, "healed": share(healed, rec.hero(p, from).life_max), "held_s": r1(held), "guarded_by_ally": self.guards.iter().filter(|g| g.on == p && g.by != p && from <= g.at && g.at <= until && index(g.by).is_some()).flat_map(|g| g.kinds.clone()).collect::<BTreeSet<_>>(), "by": by.iter().map(|e| self.c.hero(*e).unit.clone()).collect::<Vec<_>>() })
    }
    fn dangers(&self, out: &mut Vec<Value>) {
        let rec = self.rec;
        for p in 1..=10u8 {
            let hurt: Vec<Blow> = self.blows[p as usize - 1].iter().filter(|b| !b.dealt && b.life > 0.0).copied().collect();
            let mut k = 0;
            while k < hurt.len() {
                let t = hurt[k].at;
                let h = rec.hero(p, t);
                // the life that is gone, not the blows: those may have gone into a shield or been healed
                let lost = (t.saturating_sub(ticks(rule("burst_s")))..t).map(|x| rec.hero(p, x)).filter(|x| x.alive && x.tag == h.tag).map(|x| x.life).fold(0.0, f32::max) - h.life;
                let why = if h.life_max <= 0.0 || !h.alive { None } else if h.life / h.life_max <= rule("brink_share") { Some("brink") } else if lost / h.life_max >= rule("burst_share") { Some("burst") } else { None };
                let Some(why) = why else { k += 1; continue };
                // to the last blow with no longer calm in between
                let mut n = k;
                while n + 1 < hurt.len() && hurt[n + 1].at <= hurt[n].at + ticks(rule("calm_s")) { n += 1 }
                let end = (hurt[n].at + ticks(rule("calm_s"))).min(rec.end() - 1);
                let lived = self.fell(p, t, end).is_none();
                let least = (t..=end).map(|x| rec.hero(p, x)).filter(|h| h.alive).map(|h| h.life / h.life_max.max(1.0)).fold(1.0, f32::min);
                let base = rec.base(self.side(p));
                let mut v = self.line("danger", t, p, json!({ "why": why, "lived": lived, "least": r2(least), "lasted_s": r1((hurt[n].at - t) as f32 / SECOND as f32), "homewards": r1(far(h.at, base) - far(rec.hero(p, end).at, base)), "did": self.did(p, t, hurt[n].at.max(t + ticks(2.0)).min(end)) }));
                v["choice"]["enemy_fell"] = json!(self.foes(p).filter(|e| self.fell(*e, t, end).is_some_and(|q| far(q, rec.hero(p, t).at) <= 2.0 * self.c.sight(p))).count());
                out.push(v);
                k = n + 1;
            }
        }
    }
    fn deaths(&self, out: &mut Vec<Value>) {
        let rec = self.rec;
        for (t, p, _, _) in rec.deaths().filter(|d| index(d.1).is_some() && d.0 > rec.gates()) {
            let back = |s: f32| t.saturating_sub(ticks(s));
            // the stream shows the body from the loop of the event on
            let life = |s: f32| { let h = rec.hero(p, back(s)); share(h.life, h.life_max) };
            let first = { let all = &self.blows[p as usize - 1]; let mut k = all.partition_point(|b| b.at <= t); let end = k; while k > 0 && (k == end || all[k - 1].at + ticks(rule("pause_s")) >= all[k].at) { k -= 1; if k == 0 { break } } all.get(k).filter(|_| end > 0).map_or(t, |b| b.at.min(t)) };
            let from = back(10.0);
            let mut by = BTreeMap::<PlayerId, f32>::new();
            for b in self.blows_in(p, from, t).filter(|b| !b.dealt) { *by.entry(b.other).or_default() += b.life }
            let mut others = 0.0;
            for d in rec.damage.iter().filter(|d| d.hero && d.victim_player == p && from <= d.tick && d.tick <= t && index(d.player).is_none()) { others += d.amount }
            let max = rec.hero(p, back(1.0)).life_max;
            let when = back(5.0);
            out.push(self.line("death", when, p, json!({ "death_loop": t, "life_10_5_2": [life(10.0), life(5.0), life(2.0)], "fight_s": r1((t - first) as f32 / SECOND as f32), "attackers": by.len(), "by_others": share(others, max), "did": self.did(p, when, t - 1) })));
        }
    }
    fn saves(&self, out: &mut Vec<Value>) {
        let rec = self.rec;
        for u in rec.uses.iter().filter(|u| u.at >= rec.gates() && u.at + 32 < rec.end() && OWN.contains(&rec.ability(u).slot.as_str())) {
            let (p, t) = (u.player, u.at);
            let (h, soon) = (rec.hero(p, t), rec.hero(p, t + 8));
            let under = self.blows_in(p, t.saturating_sub(ticks(2.0)), t).any(|b| !b.dealt);
            let foe = self.nearest(p, t).filter(|n| n.1 <= self.c.sight(p));
            if !h.alive || !soon.alive || h.life_max <= 0.0 { continue }
            let moved = far(h.at, soon.at);
            let dash = moved > h.arms.speed.max(4.4) * 0.5 * 1.5 + 1.0;
            // what this very button put on its own hero
            let own = &rec.ability(u).behaviors;
            let guards: BTreeSet<&str> = self.guards.iter().filter(|g| g.on == p && g.by == p && t.saturating_sub(4) <= g.at && g.at <= t + 16 && own.contains_key(&g.name)).flat_map(|g| g.kinds.iter().map(String::as_str)).collect();
            let heal: f32 = rec.heals.iter().filter(|x| x.hero && x.target_player == p && x.player == p && t <= x.tick && x.tick <= t + 32 && rec.own_heal(p, x.effect)).map(|x| x.amount).sum::<f32>() / h.life_max;
            let mut what = Vec::new();
            let to = foe.map(|(e, d)| r1(far(soon.at, rec.hero(e, t).at) - d));
            // a dash at the enemy is an attack
            if dash && to.is_none_or(|x| x >= rule("dash_cells") as f64) { what.push("dash") }
            what.extend(&guards);
            // a healer's usual round is no rescue: life must have been missing
            let lost = (t.saturating_sub(ticks(rule("burst_s")))..t).map(|x| rec.hero(p, x)).filter(|x| x.alive && x.tag == h.tag).map(|x| x.life).fold(0.0, f32::max) - h.life;
            let need = h.life / h.life_max <= rule("half_life") || lost / h.life_max >= rule("need_share");
            // without blows and without lost life there is nothing to be saved from
            if !under && !need { continue }
            if need && heal >= rule("save_share") { what.push("heal") }
            if what.is_empty() { continue }
            out.push(self.line("save", t, p, json!({ "what": what, "slot": slot(rec.ability(u)), "ability": rec.ability(u).ability, "under_blows": under, "need": need, "from_foe": to, "moved": r1(moved), "heal": r2(heal) })));
        }
    }
    fn combos(&self, out: &mut Vec<Value>) {
        let rec = self.rec;
        for p in 1..=10u8 {
            let own: Vec<&Use> = self.uses_in(p, rec.gates(), rec.end()).collect();
            let mut k = 0;
            while k < own.len() {
                let mut n = k;
                while n + 1 < own.len() && own[n + 1].at <= own[n].at + ticks(rule("combo_gap_s")) { n += 1 }
                let (from, until) = (own[k].at, own[n].at);
                let hit: BTreeSet<PlayerId> = self.blows_in(p, from, until + ticks(3.0)).filter(|b| b.dealt).map(|b| b.other).collect();
                if n > k && !hit.is_empty() {
                    let hurt: f32 = self.blows_in(p, from, until + ticks(3.0)).filter(|b| b.dealt).map(|b| b.life).sum();
                    let steps: Vec<Value> = own[k..=n].iter().map(|u| json!([slot(rec.ability(u)), r2((u.at - from) as f32 / SECOND as f32)])).collect();
                    let fell = hit.iter().filter(|e| self.fell(**e, from, until + ticks(4.0)).is_some()).count();
                    out.push(self.line("combo", from, p, json!({ "steps": steps, "names": own[k..=n].iter().map(|u| rec.ability(u).ability.clone()).collect::<Vec<_>>(), "hit": hit.len(), "damage": hurt.round(), "fell": fell })));
                }
                k = n + 1;
            }
        }
    }

    // ------------------------------------------------------------ the map

    fn homes(&self, doing: &[Vec<String>], out: &mut Vec<Value>) {
        let rec = self.rec;
        let stone = rec.abilities.iter().position(|a| a == "Hearthstone");
        for p in 1..=10u8 {
            let base = rec.base(self.side(p));
            let mut t = rec.gates() + ticks(30.0);
            let mut farthest = 0.0f32;
            while t < rec.end() {
                let (a, b) = (rec.hero(p, t - 1), rec.hero(p, t));
                let came = a.alive && b.alive && far(a.at, base) > rule("base_cells") && far(b.at, base) <= rule("base_cells");
                farthest = if b.alive { farthest.max(far(a.at, base)) } else { 0.0 };
                // round the hall, or one that never leaves it
                if !came || farthest < 2.0 * rule("base_cells") { t += 1; continue }
                farthest = 0.0;
                let leap = far(a.at, b.at) > rule("base_cells");
                // the stone: when it was asked for the last time before the leap
                let asked = rec.commands[..rec.commands.partition_point(|x| x.0 <= t)].iter().rev().take_while(|x| x.0 + ticks(15.0) >= t).filter(|x| x.1 == p && matches!(&x.2, Input::Order { ability: Some((l, _)), .. } if Some(*l as usize) == stone)).map(|x| x.0).next();
                let s = ((t - rec.gates()) / SECOND) as usize;
                let busy = |w: &str| !matches!(w, "road" | "wait" | "base" | "dead");
                // on foot: back to where it turned homewards, that is, was the furthest before it began to come only nearer
                let turned = { let (mut far_at, mut x) = (t, t); while x > rec.gates() && rec.hero(p, x - 1).alive { x -= 1; let d = far(rec.hero(p, x).at, base); if d > far(rec.hero(p, far_at).at, base) { far_at = x } else if d < far(rec.hero(p, far_at).at, base) - rule("away_cells") { break } } far_at };
                // a retreat with blows is no way home: it begins after the last of them
                let quiet = self.blows_in(p, turned, t).last().map_or(turned, |b| b.at + 1).min(t);
                let when = if leap { asked.unwrap_or(t - 1) } else { quiet };
                if !leap && far(rec.hero(p, when).at, base) < rule("home_cells") { while t < rec.end() && rec.hero(p, t).alive && far(rec.hero(p, t).at, base) <= rule("base_cells") { t += 1 } t += 1; continue }
                // its second in the list began before it was there
                let back = (s + 2..doing[p as usize - 1].len()).find(|k| busy(&doing[p as usize - 1][*k])).map(|k| k - s);
                out.push(self.line("home", when, p, json!({ "way": if leap { if asked.is_some() { "stone" } else { "leap" } } else { "foot" }, "there_s": r1((t - when) as f32 / SECOND as f32), "back_s": back, "cells": r1(far(rec.hero(p, when).at, base)) })));
                // the next time only after it has left
                while t < rec.end() && rec.hero(p, t).alive && far(rec.hero(p, t).at, base) <= rule("base_cells") { t += 1 }
                t += 1;
            }
        }
    }
    fn camps(&self, doing: &[Vec<String>], out: &mut Vec<Value>) {
        let rec = self.rec;
        for s in rec.source.game.named("JungleCampCapture") {
            let (t, side, id) = (s.at, (s.number("TeamID") as u8).wrapping_sub(1), s.number("CampID"));
            if side > 1 { continue }
            let Some(place) = rec.source.game.named("JungleCampInit").find(|c| c.number("CampID") == id).map(|c| c.place()) else { continue };
            let hits: Vec<(Tick, PlayerId)> = rec.damage.iter().filter(|d| !d.hero && d.tick <= t && d.tick + ticks(120.0) >= t && index(d.player).is_some() && far(d.place, place) <= 14.0 && self.kinds.get(&d.victim).is_some_and(|u| self.has(&u.kind, "Creep") && !matches!(u.player, 11 | 12))).map(|d| (d.tick, d.player)).collect();
            let mut from = t;
            for h in hits.iter().rev() { if h.0 + ticks(10.0) >= from { from = h.0 } else { break } }
            let who: BTreeMap<PlayerId, u32> = hits.iter().filter(|h| h.0 >= from).fold(BTreeMap::new(), |mut m, h| { *m.entry(h.1).or_default() += 1; m });
            let own: Vec<PlayerId> = who.keys().copied().filter(|p| self.side(*p) == side).collect();
            let theirs = who.len() - own.len();
            let lead = own.iter().max_by_key(|p| who[p]).copied();
            let k = ((from.saturating_sub(rec.gates())) / SECOND) as usize;
            let others: Vec<&str> = rec.of_team(side).filter(|p| !own.contains(p)).map(|p| doing[p as usize - 1].get(k).map_or("", String::as_str)).collect();
            let next = self.goals.iter().find(|g| g.until >= t).map(|g| (g.from as i64 - t as i64) / SECOND as i64);
            let choice = json!({ "camp": s.text("CampType"), "taken_loop": t, "seconds": r1((t - from) as f32 / SECOND as f32), "who": own.iter().map(|p| self.c.hero(*p).unit.clone()).collect::<Vec<_>>(), "roles": own.iter().map(|p| rec.role(*p)).collect::<Vec<_>>(), "enemies_hit_it": theirs, "others": others, "goal_in_s": next, "own_half": !rec.beyond(side, place), "place": [r1(place[0]), r1(place[1])] });
            // a camp taken without a blow of a hero has nobody who decided
            let mut v = match lead { Some(p) => self.line("camp", from, p, choice), None => json!({ "m": self.number, "kind": "camp", "loop": from, "clock": self.clock(from), "p": 0, "side": side, "choice": choice, "after": self.after(side, None, from) }) };
            v["side"] = json!(side);
            out.push(v);
        }
    }
    fn goal_lines(&self, doing: &[Vec<String>], out: &mut Vec<Value>) {
        let rec = self.rec;
        for g in &self.goals {
            let last = g.until.min(g.from + ticks(rule("goal_after_s"))).min(rec.end() - 1);
            for side in 0..2u8 {
                let mut came = Vec::new();
                for p in rec.of_team(side) {
                    let first = (g.from.saturating_sub(ticks(5.0))..=last).step_by(4).find(|t| { let h = rec.hero(p, *t); h.alive && g.places.iter().any(|q| far(*q, h.at) <= self.c.sight(p)) });
                    if let Some(t) = first { let h = rec.hero(p, t); came.push((p, (t as f32 - g.from as f32) / SECOND as f32, share(h.life, h.life_max), if h.energy_max > 0.0 { Some(share(h.energy, h.energy_max)) } else { None })) }
                }
                let k = ((g.from.saturating_sub(rec.gates())) / SECOND) as usize;
                let rest: Vec<&str> = rec.of_team(side).filter(|p| !came.iter().any(|c| c.0 == *p)).map(|p| doing[p as usize - 1].get(k + 15).map_or("", String::as_str)).collect();
                let lead = came.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map_or_else(|| rec.of_team(side).next().unwrap_or(1), |c| c.0);
                let mut v = self.line("goal", g.from, lead, json!({ "came": came.len(), "first_s": came.iter().map(|c| c.1).fold(None, |m: Option<f32>, x| Some(m.map_or(x, |m| m.min(x)))).map(r1), "arrive_s": came.iter().map(|c| r1(c.1)).collect::<Vec<_>>(), "life": came.iter().map(|c| c.2).collect::<Vec<_>>(), "mana": came.iter().map(|c| c.3).collect::<Vec<_>>(), "rest": rest, "begin_told": g.told, "lasts_s": (g.until - g.from) / SECOND, "places": g.places.iter().map(|p| [r1(p[0]), r1(p[1])]).collect::<Vec<_>>() }));
                v["after_end"] = self.after(side, None, g.until.min(rec.end() - 1));
                out.push(v);
            }
        }
    }
    fn ping_lines(&self, out: &mut Vec<Value>) {
        let rec = self.rec;
        for (t, p, at, option) in self.pings.iter().filter(|x| x.0 >= rec.gates() && x.0 + ticks(10.0) < rec.end()) {
            let there = |a: PlayerId, t: Tick| { let h = rec.hero(a, t); h.alive && far(h.at, *at) <= self.c.sight(a) };
            let mates: Vec<PlayerId> = rec.of_team(self.side(*p)).filter(|a| a != p).collect();
            let (before, later) = (mates.iter().filter(|a| there(**a, *t)).count(), mates.iter().filter(|a| !there(**a, *t) && there(**a, *t + ticks(10.0))).count());
            out.push(self.line("ping", *t, *p, json!({ "option": option, "place": [r1(at[0]), r1(at[1])], "there": before, "came": later, "cells": r1(far(rec.hero(*p, *t).at, *at)) })));
        }
    }
    fn whole(&self, doing: &[Vec<String>], build: u64, lines: &[Value]) -> Value {
        let rec = self.rec;
        let minutes = (rec.end() - rec.gates()) as f32 / (60 * SECOND) as f32;
        let heroes: Vec<Value> = (1..=10u8).map(|p| {
            let mut spent = BTreeMap::<&str, u32>::new();
            for w in &doing[p as usize - 1] { *spent.entry(if w.starts_with("lane") { "lane" } else { w }).or_default() += 1 }
            let orders = rec.commands.iter().filter(|x| x.1 == p && x.0 >= rec.gates() && matches!(x.2, Input::Order { .. })).count();
            json!({ "p": p, "side": self.side(p), "hero": self.c.hero(p).unit, "role": rec.role(p), "seconds": spent, "deaths": rec.deaths().filter(|d| d.1 == p).count(), "orders_a_minute": r1(orders as f32 / minutes) })
        }).collect();
        // on how many lanes a side had somebody, and how many stood together, in shares of the seconds
        let sides: Vec<Value> = (0..2u8).map(|side| {
            let (mut held, mut group, mut n) = (BTreeMap::<usize, u32>::new(), BTreeMap::<usize, u32>::new(), 0u32);
            // the same while no event of the map is on or less than a minute away
            let (mut quiet_held, mut quiet_group, mut quiet) = (BTreeMap::<usize, u32>::new(), BTreeMap::<usize, u32>::new(), 0u32);
            for s in 0..doing[0].len() {
                let t = rec.gates() + s as u32 * SECOND;
                let own: Vec<PlayerId> = rec.of_team(side).filter(|p| rec.hero(*p, t).alive).collect();
                let lanes = own.iter().map(|p| doing[*p as usize - 1][s].as_str()).filter(|w| w.starts_with("lane")).collect::<BTreeSet<_>>().len();
                let largest = own.iter().map(|p| own.iter().filter(|a| far(rec.hero(**a, t).at, rec.hero(*p, t).at) <= self.c.sight(*p)).count()).max().unwrap_or(0);
                *held.entry(lanes).or_default() += 1;
                *group.entry(largest).or_default() += 1;
                if self.goals.iter().all(|g| t + 60 * SECOND < g.from || g.until < t) { *quiet_held.entry(lanes).or_default() += 1; *quiet_group.entry(largest).or_default() += 1; quiet += 1 }
                n += 1;
            }
            let [took, left] = self.land.experience(side + 1, None, 0.0, f32::MAX);
            let part = |m: BTreeMap<usize, u32>, n: u32| m.into_iter().map(|(k, v)| (k.to_string(), r2(v as f32 / n.max(1) as f32))).collect::<BTreeMap<_, _>>();
            let of = |m| part(m, n);
            json!({ "side": side, "won": rec.source.game.winner == Some(side), "lanes_held": of(held), "largest_group": of(group), "quiet_s": quiet, "quiet_lanes_held": part(quiet_held, quiet), "quiet_largest_group": part(quiet_group, quiet), "soaked": share(took, took + left), "level": rec.of_team(side).map(|p| rec.hero(p, rec.end() - 1).level).max() })
        }).collect();
        let mut kinds = BTreeMap::<&str, u32>::new();
        for l in lines { *kinds.entry(l["kind"].as_str().unwrap_or("")).or_default() += 1 }
        json!({ "m": self.number, "kind": "match", "map": rec.source.game.map, "build": build, "minutes": r1(minutes), "gates": rec.gates(), "end": rec.end(), "lanes": self.land.lanes.len(), "sides": sides, "heroes": heroes, "goals": self.goals.len(), "lines": kinds, "rules": RULES.iter().map(|r| (r.0, r2(r.1))).collect::<BTreeMap<_, _>>() })
    }
}
const OWN: [&str; 5] = ["Ability1", "Ability2", "Ability3", HEROIC, "Trait"];
fn slot(a: &Ability) -> &'static str { match a.slot.as_str() { "Ability1" => "Q", "Ability2" => "W", "Ability3" => "E", "Trait" => "D", _ => "R" } }

/// Marks for the allies and the beacons that got an owner: the readers of the match do not keep them.
type Told = (Vec<(Tick, PlayerId, [f32; 2], u64)>, Vec<(Tick, u32, u8)>, u64);
fn told(replay: &Path) -> Result<Told> {
    use hots_formats::stormreplay::{EventStream, SchemaPolicy, StormReplay};
    let schema = schema()?;
    let r = StormReplay::open(replay, &schema, SchemaPolicy::CompatibilityProbe).map_err(|e| e.to_string())?;
    let (mut users, mut owners, mut pings) = (HashMap::<u32, u8>::new(), Vec::new(), Vec::new());
    for e in r.events(&schema, EventStream::Tracker).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        let word = |k: &str| e.payload[k].as_u64();
        if e.name.ends_with("SPlayerSetupEvent") { if let (Some(u), Some(k)) = (word("m_userId"), word("m_playerId")) { users.insert(u as u32, k as u8); } }
        if e.name.ends_with("SUnitOwnerChangeEvent") { owners.push((e.game_loop, engine_tag(word("m_unitTagIndex").unwrap_or(0), word("m_unitTagRecycle").unwrap_or(0)), word("m_controlPlayerId").unwrap_or(0) as u8)) }
    }
    for e in r.events(&schema, EventStream::Game).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        if !e.name.ends_with("STriggerPingEvent") { continue }
        let at = |k: &str| e.payload["m_point"][k].as_i64().map(|v| cells(v as i32));
        if let (Some(p), Some(x), Some(y)) = (e.user_id.and_then(|u| users.get(&u)), at("x"), at("y")) { pings.push((e.game_loop, *p, [x, y], e.payload["m_option"].as_u64().unwrap_or(0))) }
    }
    Ok((pings, owners, r.header.build as u64))
}
fn goals(rec: &Recording, c: &Context, owners: &[(Tick, u32, u8)], table: &Value) -> Vec<Goal> {
    let game = &rec.source.game;
    let row = &table[game.map.as_str()];
    let words = |k: &str| -> Vec<String> { row[k].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect() };
    // places that belong to it besides: the mine is larger than what one sees from its middle
    let also: Vec<[f32; 2]> = { let k = words("also"); game.units.iter().filter(|u| k.contains(&u.kind)).map(|u| u.place).collect() };
    let (born, owned, marks) = (words("born"), words("owned"), words("marks"));
    let ends: Vec<Tick> = row["until"].as_str().filter(|e| !e.is_empty()).map(|e| game.named(e).map(|s| s.at).collect()).unwrap_or_default();
    let longest = ticks(150.0);
    let mut out: Vec<Goal> = Vec::new();
    if !born.is_empty() {
        for u in game.units.iter().filter(|u| born.contains(&u.kind) && u.at > rec.gates()) {
            let gone = u.gone.map_or(u.at + ticks(60.0), |g| g.0);
            // those that come together, or one after another while the event goes on, are one event
            match out.last_mut() {
                Some(g) if u.at <= g.from + ticks(5.0) || (row["until"].is_string() && u.at <= g.until + ticks(20.0)) => { if u.at <= g.from + ticks(5.0) && !g.places.iter().any(|p| far(*p, u.place) < 15.0) { g.places.push(u.place) } g.until = g.until.max(gone) }
                _ => out.push(Goal { from: u.at, until: gone, places: vec![u.place], told: true }),
            }
        }
    }
    if !owned.is_empty() {
        let places: HashMap<u32, [f32; 2]> = game.units.iter().filter(|u| owned.contains(&u.kind)).map(|u| (u.tag, u.place)).collect();
        for (at, tag, _) in owners.iter().filter(|o| matches!(o.2, 11 | 12)) {
            let Some(_) = places.get(tag) else { continue };
            match out.last_mut() { Some(g) if *at <= g.until + ticks(30.0) && !ends.iter().any(|e| g.from < *e && *e <= *at) => g.until = *at + 1, _ => out.push(Goal { from: *at, until: *at + 1, places: places.values().copied().collect(), told: true }) }
        }
    }
    if let Some(end) = row["ends"].as_str() {
        let all: Vec<[f32; 2]> = game.units.iter().filter(|u| marks.contains(&u.kind)).map(|u| u.place).collect();
        for s in game.named(end) {
            // the one who stood nearest to a mark took it
            let Some(place) = all.iter().min_by(|a, b| { let d = |q: &[f32; 2]| (1..=10u8).map(|p| rec.hero(p, s.at)).filter(|h| h.alive).map(|h| far(h.at, *q)).fold(f32::MAX, f32::min); d(a).total_cmp(&d(b)) }) else { continue };
            out.push(Goal { from: s.at.saturating_sub(ticks(rule("goal_before_s"))), until: s.at, places: vec![*place], told: false });
        }
    }
    for g in &mut out { if let Some(e) = ends.iter().find(|e| **e > g.from) { g.until = *e } g.until = g.until.min(g.from + longest).min(rec.end() - 1) }
    for g in &mut out { g.places.extend(&also) }
    out.retain(|g| g.from < c.rec.end());
    out.sort_by_key(|g| g.from);
    out
}
fn run(args: &[String]) -> Result<()> {
    let option = |n: &str| args.iter().position(|a| a == n).and_then(|k| args.get(k + 1)).cloned();
    let replay = option("--replay").map(PathBuf::from);
    let number = option("--number").and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut source = match &replay {
        Some(r) => Source::open(Files { stream: PathBuf::from(&args[0]), replay: r.clone() })?,
        None => without_replay(PathBuf::from(&args[0]), &option("--map").ok_or("нужен --replay или --map")?)?,
    };
    if let Some(m) = option("--minutes").and_then(|m| m.parse::<f32>().ok()) {
        let g = &mut source.game;
        let until = g.gates + ticks(m * 60.0);
        if until < g.over { (g.over, g.winner) = (until, None); g.stats.retain(|s| s.at <= until) }
    }
    let kinds = match option("--guards") { Some(f) => serde_json::from_slice(&std::fs::read(&f).map_err(|e| format!("{f}: {e}"))?).map_err(|e| e.to_string())?, None => HashMap::new() };
    let mut ear = Ear { rec: Recording::new(&source), kinds, guards: Vec::new(), owners: Vec::new(), owned: HashMap::new() };
    ear.rec.clicked = replay.is_some() && !args.iter().any(|a| a == "--by-engine");
    drive(&source, &mut ear, None)?;
    let (rec, guards, seen) = (ear.rec, ear.guards, ear.owners);
    let c = Context::new(&rec, Settings::default());
    let (pings, owners, build) = match &replay { Some(r) => told(r)?, None => (Vec::new(), seen, 0) };
    let table: Value = serde_json::from_str(include_str!("goals.json")).map_err(|e| e.to_string())?;
    let mut blows: Vec<Vec<Blow>> = vec![Vec::new(); 10];
    let enemies = |a: PlayerId, b: PlayerId| index(a).is_some() && index(b).is_some() && rec.team(a) != rec.team(b);
    for d in rec.damage.iter().filter(|d| d.hero && d.amount + d.absorbed > 0.0 && enemies(d.player, d.victim_player)) {
        blows[d.player as usize - 1].push(Blow { at: d.tick, other: d.victim_player, dealt: true, life: d.amount.max(d.shield) });
        blows[d.victim_player as usize - 1].push(Blow { at: d.tick, other: d.player, dealt: false, life: d.amount.max(d.shield) });
    }
    for h in rec.control.iter().filter(|h| enemies(h.source, h.target)) {
        blows[h.source as usize - 1].push(Blow { at: h.start, other: h.target, dealt: true, life: 0.0 });
        blows[h.target as usize - 1].push(Blow { at: h.start, other: h.source, dealt: false, life: 0.0 });
    }
    blows.iter_mut().for_each(|b| b.sort_by_key(|b| b.at));
    let m = Match { land: land(&c), goals: goals(&rec, &c, &owners, &table), model: Model::own(), story: Story::of(&source.game), kinds: source.game.units.iter().map(|u| (u.tag, u)).collect(), blows, pings, guards, number, c: &c, rec: &rec };
    let (doing, at_it) = m.doing();
    let mut out = Vec::new();
    m.goes(&doing, &at_it, &mut out);
    m.meets(&mut out);
    m.leaves(&mut out);
    m.dangers(&mut out);
    m.deaths(&mut out);
    m.saves(&mut out);
    m.homes(&doing, &mut out);
    m.combos(&mut out);
    m.camps(&doing, &mut out);
    m.goal_lines(&doing, &mut out);
    m.ping_lines(&mut out);
    out.sort_by_key(|v| v["loop"].as_u64());
    let whole = m.whole(&doing, build, &out);
    println!("{} {}: {}", number, source.game.map, whole["lines"]);
    let text: String = std::iter::once(&whole).chain(&out).map(|v| v.to_string() + "\n").collect();
    std::fs::write(option("--out").ok_or("нужен --out")?, text).map_err(|e| e.to_string())
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" { println!("decisions ПОТОК.hsim --replay РЕПЛЕЙ (или --map КАРТА) --out ФАЙЛ.jsonl [--number N] [--guards ФАЙЛ] [--by-engine] [--minutes N]"); return }
    if let Err(e) = run(&args) { eprintln!("decisions: {e}"); std::process::exit(1) }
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
