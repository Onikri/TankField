//! What the modules judge by: every hero in every loop, every blow, heal, control, command, attack, use of an ability, missile and wave.
//! It is itself a sink; most questions need what comes later ("would it have died in two seconds"), so the modules ask it after the match.
use crate::source::*;
use crate::telemetry::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A cooldown or a charge of an ability has begun.
#[derive(Clone, Debug)]
pub struct Use { pub at: Tick, pub player: PlayerId, pub ability: usize }
/// A missile in flight as the engine moved it.
#[derive(Clone, Debug)]
pub struct Missile { pub kind: u32, pub player: PlayerId, pub born: Tick, pub from: [f32; 2], pub first_v: [f32; 2], pub gone: Tick, pub to: [f32; 2] }
/// Where the two sides' minions of a lane meet: 0 at the first side's own end, 1 at the other's.
#[derive(Clone, Copy, Debug)]
pub struct Front { pub at: Tick, pub lane: usize, pub share: f32, pub place: [f32; 2] }
#[derive(Clone, Debug)]
pub struct Structure { pub tag: u32, pub team: u8, pub place: [f32; 2], pub kind: String, pub range: f32, /// built later than the match began: a town a side has taken
    pub came: Tick, pub gone: Tick }
impl Structure { pub fn stands(&self, at: Tick) -> bool { self.came <= at && self.gone > at } }
#[derive(Clone, Debug)]
pub struct Lane { pub number: i32, pub name: String, pub ends: [[f32; 2]; 2] }

pub struct Recording<'a> {
    pub source: &'a Source,
    pub first: Tick,
    pub heroes: Vec<[HeroState; 10]>,
    pub damage: Vec<DamageEvent>, pub heals: Vec<HealEvent>, pub control: Vec<CrowdControlEvent>, pub lost: Vec<XpExpiredEvent>, pub talents: Vec<TalentAttributionEvent>,
    pub commands: Vec<(Tick, PlayerId, Input)>,
    /// Not so in a match of the computer's heroes: nobody clicks there, and a cooldown that begins is all there is to tell of a press.
    pub clicked: bool,
    pub uses: Vec<Use>,
    /// Loop, place: a basic attack has left the weapon.
    pub attacks: Vec<(Tick, PlayerId)>,
    pub fountains: Vec<(Tick, PlayerId)>,
    pub sight: Vec<(Tick, Box<[Sight; 2]>)>,
    pub missiles: Vec<Missile>,
    pub fronts: Vec<Front>,
    /// What walks for a side and is no minion (mercenaries, the creatures of an event): where each stood, once a second while it lived.
    pub walkers: HashMap<u32, Vec<(Tick, [f32; 2])>>,
    pub lanes: Vec<Lane>,
    pub structures: Vec<Structure>,
    pub effects: Vec<String>,
    /// Ability links of the commands, by number.
    pub abilities: Vec<String>,
    /// Place, ability: from which loop on it could be used or not. It can when nothing of its cooldown is left and every charge is there.
    pub ready: BTreeMap<(PlayerId, usize), Vec<(Tick, bool)>>,
    /// The abilities of the ten, by catalog index, with the name their cooldown goes by.
    links: Vec<HashMap<String, usize>>,
    is_missile: BTreeSet<u32>,
    /// Effects by number: who healed with it, as bits of places; and those of the buttons everybody has.
    healers: HashMap<u32, u16>,
    shared: BTreeSet<String>,
    flying: HashMap<u32, (usize, Tick)>,
    lane_of: HashMap<u32, usize>,
    arms: [Arms; 10],
}
pub fn index(player: PlayerId) -> Option<usize> { (1..=10).contains(&player).then(|| player as usize - 1) }
/// Of the slots of a card the one the ultimate lies in.
pub const HEROIC: &str = "Heroic";

impl<'a> Recording<'a> {
    pub fn new(source: &'a Source) -> Self {
        let (game, catalog) = (&source.game, &source.catalog);
        let links = game.heroes.iter().map(|h| {
            let mut names = HashMap::new();
            // the last first: what a form of the hero shares with a button of its own is that button's; a button's two forms are the first's
            let own: Vec<(usize, &Ability)> = catalog.abilities.iter().enumerate().filter(|(_, a)| a.unit == h.unit).collect();
            let first = |a: &Ability, k: usize| own.iter().filter(|(_, o)| !a.cooldown.is_empty() && o.cooldown == a.cooldown).min_by_key(|(n, o)| (o.slot == HEROIC, format!("Abil/{}", o.ability) != o.cooldown, *n)).map_or(k, |f| f.0);
            for (k, a) in own.iter().map(|(k, a)| (first(a, *k), *a)) {
                for name in [a.cooldown.clone(), a.charge.clone(), format!("Abil/{}", a.ability)] { if !name.is_empty() { names.entry(name).or_insert(k); } }
            }
            names
        }).collect();
        let kind = |k: &str| catalog.units.get(k);
        let structures = game.units.iter().filter(|u| matches!(u.player, 11 | 12) && kind(&u.kind).is_some_and(|k| k.has("Structure")))
            .map(|u| Structure { tag: u.tag, team: u.player - 11, place: u.place, range: kind(&u.kind).map_or(0.0, |k| k.weapon), kind: u.kind.clone(), came: u.at, gone: u.gone.map_or(Tick::MAX, |g| g.0) }).collect();
        let walkers = game.units.iter().filter(|u| matches!(u.player, 11 | 12) && kind(&u.kind).is_none_or(|k| k.speed > 0.0 && !k.has("Minion"))).map(|u| (u.tag, Vec::new())).collect();
        let (lanes, lane_of) = lanes(game, |k| catalog.units.get(k).is_some_and(|u| u.has("Minion")));
        Self {
            source, first: 0, heroes: Vec::new(), damage: Vec::new(), heals: Vec::new(), control: Vec::new(), lost: Vec::new(), talents: Vec::new(), commands: Vec::new(), clicked: true, uses: Vec::new(),
            attacks: Vec::new(), fountains: Vec::new(), sight: Vec::new(), missiles: Vec::new(), fronts: Vec::new(), walkers, lanes, structures, effects: Vec::new(), abilities: Vec::new(), ready: BTreeMap::new(), links,
            healers: HashMap::new(), shared: catalog.abilities.iter().filter(|a| matches!(a.slot.as_str(), "Interact" | "Hearth")).flat_map(|a| a.effects.keys().cloned()).collect(),
            is_missile: source.types.iter().filter(|(_, n)| catalog.missiles.contains(n)).map(|(k, _)| *k).collect(), flying: HashMap::new(), lane_of, arms: [Arms::default(); 10],
        }
    }
    /// The lane a minion walks.
    pub fn lane(&self, tag: u32) -> Option<usize> { self.lane_of.get(&tag).copied() }
    /// Whether the ability could be used at that loop.
    pub fn heroic_ready(&self, player: PlayerId, ability: usize, tick: Tick) -> bool { self.ready.get(&(player, ability)).is_some_and(|all| { let k = all.partition_point(|r| r.0 <= tick); k > 0 && all[k - 1].1 }) }
    /// The experience a side has at a loop.
    pub fn xp(&self, team: u8, tick: Tick) -> f32 { self.of_team(team).map(|p| self.hero(p, tick).xp).fold(0.0, f32::max) }
    /// Whether an effect is of a button the hero presses, not of a trait, a globe or a well.
    pub fn pressed(&self, player: PlayerId, effect: u32) -> bool {
        let (Some(e), unit) = (self.effects.get(effect as usize), &self.source.game.heroes[player as usize - 1].unit) else { return false };
        self.source.catalog.abilities.iter().any(|a| a.unit == *unit && matches!(a.slot.as_str(), HEROIC | "Ability1" | "Ability2" | "Ability3") && a.effects.contains_key(e))
    }
    /// Whether a heal is the hero's own doing. A globe, a well, the stone and the hall heal several heroes who have nothing else in common; the
    /// game's own score leaves them out as well.
    pub fn own_heal(&self, player: PlayerId, effect: u32) -> bool {
        let units: BTreeSet<&str> = (0..10).filter(|k| self.healers.get(&effect).is_some_and(|m| m >> k & 1 != 0)).map(|k| self.source.game.heroes[k].unit.as_str()).collect();
        index(player).is_some() && units.len() <= 1 && !self.effects.get(effect as usize).is_some_and(|e| self.shared.contains(e))
    }
    /// Whether the other side sees that hero's ground.
    pub fn sees_hero(&self, player: PlayerId, tick: Tick) -> bool { self.hero(player, tick).seen }
    pub fn end(&self) -> Tick { self.first + self.heroes.len() as Tick }
    pub fn at(&self, tick: Tick) -> &[HeroState; 10] { &self.heroes[(tick.saturating_sub(self.first) as usize).min(self.heroes.len().saturating_sub(1))] }
    pub fn hero(&self, player: PlayerId, tick: Tick) -> &HeroState { &self.at(tick)[player as usize - 1] }
    pub fn team(&self, player: PlayerId) -> Option<u8> { self.source.team(player) }
    pub fn gates(&self) -> Tick { self.source.game.gates }
    pub fn of_team(&self, team: u8) -> impl Iterator<Item = PlayerId> + '_ { self.source.game.heroes.iter().filter(move |h| h.team == team).map(|h| h.place) }
    pub fn ability(&self, u: &Use) -> &Ability { &self.source.catalog.abilities[u.ability] }
    pub fn unit_kind(&self, player: PlayerId) -> Option<&UnitKind> { self.source.catalog.units.get(&self.source.game.heroes[player as usize - 1].unit) }
    pub fn role(&self, player: PlayerId) -> &str { self.source.catalog.roles.get(&self.source.game.heroes[player as usize - 1].unit).map_or("", String::as_str) }
    /// Where a hero comes back to life: the middle of its side's returns, else where it was born.
    pub fn base(&self, team: u8) -> [f32; 2] {
        let own: Vec<[f32; 2]> = self.of_team(team).filter_map(|p| self.source.game.units.iter().find(|u| u.player == p && u.kind == self.source.game.heroes[p as usize - 1].unit).map(|u| u.place)).collect();
        let n = own.len().max(1) as f32;
        [own.iter().map(|p| p[0]).sum::<f32>() / n, own.iter().map(|p| p[1]).sum::<f32>() / n]
    }
    /// Whether a place lies on the other side's half: nearer to its base than to one's own.
    pub fn beyond(&self, team: u8, at: [f32; 2]) -> bool { far(at, self.base(team)) > far(at, self.base(1 - team)) }
    /// The cooldowns and charges that begin when a player uses this ability, by the names the facts have for them.
    pub fn clocks(&self, player: PlayerId, ability: &str) -> Vec<String> { self.links[player as usize - 1].iter().filter(|l| self.source.catalog.abilities[*l.1].ability == ability).map(|l| l.0.clone()).collect() }
    /// The loops in which a player asked for this ability: people press a button more than once.
    pub fn asks(&self, player: PlayerId, ability: &str, from: Tick, until: Tick) -> Vec<Tick> {
        let clocks = self.clocks(player, ability);
        self.commands.iter().filter(|c| from <= c.0 && c.0 <= until && c.1 == player && matches!(&c.2, Input::Order { ability: Some((link, _)), .. } if self.abilities.get(*link as usize).is_some_and(|a| a == ability || clocks.contains(&format!("Abil/{a}"))))).map(|c| c.0).collect()
    }
    pub fn deaths(&self) -> impl Iterator<Item = (Tick, PlayerId, Vec<PlayerId>, [f32; 2])> + '_ {
        self.source.game.named("PlayerDeath").map(|s| (s.at, s.number("PlayerID") as u8, s.all("KillingPlayer").map(|p| p as u8).filter(|p| *p != 0).collect(), s.place()))
    }
    /// The loops a hero lay dead.
    pub fn dead_spans(&self, player: PlayerId) -> Vec<(Tick, Tick)> {
        let (mut out, mut since) = (Vec::new(), None);
        for (k, all) in self.heroes.iter().enumerate() {
            let (h, t) = (&all[player as usize - 1], self.first + k as Tick);
            match (h.here && !h.alive, since) { (true, None) => since = Some(t), (false, Some(s)) if h.here => { out.push((s, t)); since = None } _ => {} }
        }
        if let Some(s) = since { out.push((s, self.end())) }
        out
    }
    /// Uses of the ultimate of a hero, and since when it can be used at all: the talent of the fourth tier is chosen.
    pub fn heroic(&self, player: PlayerId) -> Option<(Tick, usize)> {
        let since = self.source.game.named("TalentChosen").filter(|s| s.number("PlayerID") as u8 == player).nth(3)?.at;
        let used = self.uses.iter().find(|u| u.player == player && u.at >= since && self.ability(u).slot == HEROIC)?;
        Some((since, used.ability))
    }
}

/// The lanes from above to below as the map has them, their ends, and the lane of every unit that walks one. The script numbers the lanes
/// (TownStructureInit, Lane); the places where a side's minions are born fall into as many groups, a few steps apart within one.
fn lanes(game: &Game, minion: impl Fn(&str) -> bool) -> (Vec<Lane>, HashMap<u32, usize>) {
    let mut heights = BTreeMap::<i32, Vec<f32>>::new();
    for town in game.named("TownStructureInit") { heights.entry(town.number("Lane") as i32).or_default().push(town.place()[1]) }
    let mut all: Vec<(i32, f32)> = heights.into_iter().map(|(l, h)| (l, h.iter().sum::<f32>() / h.len() as f32)).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let names: &[&str] = match all.len() { 2 => &["Верхняя линия", "Нижняя линия"], 3 => &["Верхняя линия", "Средняя линия", "Нижняя линия"], _ => &["Линия"] };
    let mut lanes: Vec<Lane> = all.iter().enumerate().map(|(k, l)| Lane { number: l.0, name: names.get(k).map_or_else(|| format!("Линия {}", k + 1), |n| (*n).to_owned()), ends: [[0.0; 2]; 2] }).collect();
    // who leaves a globe where it dies walks a lane
    let mut dead = HashMap::<(u32, u8), Vec<&Born>>::new();
    for u in game.units.iter().filter(|u| matches!(u.player, 11 | 12) && u.kind != GLOBE) { if let Some((at, _)) = u.gone { dead.entry((at, u.player)).or_default().push(u) } }
    let kinds: BTreeSet<&str> = game.units.iter().filter(|u| u.kind == GLOBE && matches!(u.player, 11 | 12))
        .filter_map(|g| dead.get(&(g.at, 23 - g.player))?.iter().filter(|u| u.gone.is_some_and(|x| far(x.1, g.place) <= 1.5)).min_by(|a, b| far(a.gone.unwrap().1, g.place).total_cmp(&far(b.gone.unwrap().1, g.place))).map(|u| u.kind.as_str())).collect();
    // and so does everything else that comes out with them: the wizards and catapults of a wave stand between its rows, without them the groups below break apart
    let waves: Vec<&Born> = game.units.iter().filter(|u| matches!(u.player, 11 | 12) && kinds.contains(u.kind.as_str())).collect();
    let mut with = BTreeMap::<&str, (usize, usize)>::new();
    for u in game.units.iter().filter(|u| matches!(u.player, 11 | 12) && !kinds.contains(u.kind.as_str()) && minion(&u.kind)) {
        let first = waves.partition_point(|w| w.at + 8 * SECOND < u.at);
        let near = waves[first..].iter().take_while(|w| w.at <= u.at + 8 * SECOND).any(|w| w.player == u.player && far(w.place, u.place) <= 8.0);
        let e = with.entry(u.kind.as_str()).or_default(); e.0 += usize::from(near); e.1 += 1;
    }
    let kinds: BTreeSet<&str> = kinds.into_iter().chain(with.into_iter().filter(|(_, n)| n.0 * 10 >= n.1 * 9).map(|(k, _)| k)).collect();
    let walkers = || game.units.iter().filter(|u| matches!(u.player, 11 | 12) && kinds.contains(u.kind.as_str()));
    let mut of = HashMap::new();
    for side in [0u8, 1] {
        let mut places: Vec<[f32; 2]> = Vec::new();
        for u in walkers().filter(|u| u.player - 11 == side) { if !places.contains(&u.place) { places.push(u.place) } }
        let grouped = |step: f32| places.iter().fold(Vec::<Vec<[f32; 2]>>::new(), |groups, q| {
            let (near, mut rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.iter().any(|p| far(*p, *q) <= step));
            rest.push(near.into_iter().flatten().chain([*q]).collect());
            rest
        });
        // the waves of a side come out in as many groups as there are lanes; on some maps two of them are only 3 to 5 cells apart,
        // so the step narrows until they part (checked on 20 matches of 12 maps: every group then has nearly as many units, and their first come 3 s apart)
        let mut groups = (10..=50).rev().map(|tenth| grouped(tenth as f32 / 10.0)).find(|g| g.len() >= lanes.len()).unwrap_or_default();
        if groups.len() != lanes.len() { continue }
        let middle = |g: &Vec<[f32; 2]>, k: usize| g.iter().map(|p| p[k]).sum::<f32>() / g.len() as f32;
        groups.sort_by(|a, b| middle(b, 1).total_cmp(&middle(a, 1)));
        for (k, g) in groups.iter().enumerate() {
            lanes[k].ends[side as usize] = [middle(g, 0), middle(g, 1)];
            for u in walkers().filter(|u| u.player - 11 == side && g.contains(&u.place)) { of.insert(u.tag, k); }
        }
    }
    (lanes, of)
}

impl TelemetrySink for Recording<'_> {
    fn on_tick_start(&mut self, tick: Tick, world: &WorldState) {
        if self.heroes.is_empty() { self.first = tick }
        // a loop the stream skips is as the one before it
        while self.end() < tick { let last = self.heroes.last().copied().unwrap_or_default(); self.heroes.push(last) }
        self.heroes.push(*world.heroes);
        if self.abilities.is_empty() { self.abilities = world.facts.abilities.clone() }
        if self.effects.len() != world.fight.effects.len() { self.effects = world.fight.effects.clone() }
    }
    fn on_command(&mut self, tick: Tick, player: PlayerId, cmd: &GameCommand) { self.commands.push((tick, player, cmd.input.clone())) }
    fn on_damage(&mut self, e: &DamageEvent) { self.damage.push(e.clone()) }
    fn on_heal(&mut self, e: &HealEvent) {
        if let Some(k) = index(e.player) { *self.healers.entry(e.effect).or_default() |= 1 << k }
        self.heals.push(e.clone())
    }
    fn on_cc_applied(&mut self, e: &CrowdControlEvent) { self.control.push(e.clone()) }
    fn on_xp_orb_expired(&mut self, e: &XpExpiredEvent) { self.lost.push(e.clone()) }
    fn on_talent_effect(&mut self, e: &TalentAttributionEvent) { self.talents.push(e.clone()) }
    fn on_tick_end(&mut self, tick: Tick, world: &WorldState) {
        for (unit, change) in world.changes {
            let Some(k) = world.heroes.iter().position(|h| h.here && h.tag == *unit) else { continue };
            let (name, begun) = match change { Change::Cooldown { name, before, now } => (name, *before <= 0 && *now > 0), Change::Charge { name, before, now } => (name, now > before), _ => continue };
            let Some(name) = world.facts.names.get(*name as usize).filter(|_| begun) else { continue };
            if name == "Abil/FountainDrinkOnCooldown" { self.fountains.push((tick, k as u8 + 1)) }
            // an ability with a cooldown and a charge begins both in one loop
            let Some(ability) = self.links[k].get(name) else { continue };
            // the player asked for it: what a script or a buff sets going by itself is no use
            let from = self.commands.partition_point(|x| x.0 + 3 * SECOND < tick);
            if self.clicked && !self.commands[from..].iter().any(|x| x.1 == k as u8 + 1 && matches!(&x.2, Input::Order { ability: Some((link, _)), .. } if self.abilities.get(*link as usize).is_some_and(|a| self.links[k].get(&format!("Abil/{a}")) == Some(ability)))) { continue }
            // without clicks: a button's second part (its end, what it leaves behind) begins its own cooldown with the first, that is one press
            let slot = |a: usize| &self.source.catalog.abilities[a].slot;
            if !self.clicked && self.uses.iter().rev().take_while(|u| u.at + 4 >= tick).any(|u| u.player == k as u8 + 1 && u.ability != *ability && slot(u.ability) == slot(*ability)) { continue }
            { if !self.uses.iter().rev().take_while(|u| u.at == tick).any(|u| u.player == k as u8 + 1 && u.ability == *ability) { self.uses.push(Use { at: tick, player: k as u8 + 1, ability: *ability }) } }
        }
        for (k, h) in world.heroes.iter().enumerate().filter(|(_, h)| h.here) {
            let Some(f) = world.facts.units.get(&h.tag) else { continue };
            let mut now = BTreeMap::<usize, bool>::new();
            let of = |name: &u32| world.facts.names.get(*name as usize).and_then(|n| self.links[k].get(n)).copied().filter(|a| matches!(self.source.catalog.abilities[*a].slot.as_str(), HEROIC | "Ability1" | "Ability2" | "Ability3" | "Trait"));
            for (name, c) in &f.cooldowns { if let Some(a) = of(name) { *now.entry(a).or_insert(true) &= c.at_loop(tick) <= 0 } }
            for (name, c) in &f.charges { if let Some(a) = of(name) { *now.entry(a).or_insert(true) &= c.used <= 0 } }
            for (a, is) in now { let told = self.ready.entry((k as u8 + 1, a)).or_default(); if told.last().is_none_or(|r| r.1 != is) { told.push((tick, is)) } }
        }
        for (k, h) in world.heroes.iter().enumerate() {
            if h.arms.at == tick && h.arms.left > (self.arms[k].left - (tick - self.arms[k].at) as f32).max(0.0) + 1.0 { self.attacks.push((tick, k as u8 + 1)) }
            if h.here { self.arms[k] = h.arms }
        }
        for r in world.units.iter().filter(|r| self.is_missile.contains(&r.type_id)) {
            let at = place(r);
            let (n, _) = *self.flying.entry(r.tag).or_insert_with(|| { self.missiles.push(Missile { kind: r.type_id, player: r.player, born: tick, from: at, first_v: [cells(r.vx), cells(r.vy)], gone: tick, to: at }); (self.missiles.len() - 1, tick) });
            let m = &mut self.missiles[n];
            // by where it is in the next loops: the stream has no speed for what a mover carries
            if m.first_v == [0.0; 2] && tick > m.born && at != m.from { let t = (tick - m.born) as f32 / SECOND as f32; m.first_v = [(at[0] - m.from[0]) / t, (at[1] - m.from[1]) / t] }
            (m.gone, m.to) = (tick, at);
        }
        if tick % SECOND == 0 {
            self.flying.retain(|t, _| world.index.contains_key(t));
            self.sight.push((tick, world.fight.sight.clone()));
            for (tag, way) in &mut self.walkers { if let Some(r) = world.unit(*tag).filter(|r| alive(r)) { way.push((tick, place(r))) } }
            for (lane, l) in self.lanes.iter().enumerate() {
                let share = |p: [f32; 2]| { let (a, b) = (far(p, l.ends[0]), far(p, l.ends[1])); a / (a + b).max(0.01) };
                let on = |team: u8| world.units.iter().filter(move |r| r.player == 11 + team && alive(r)).filter(|r| self.lane_of.get(&r.tag) == Some(&lane)).map(|r| (share(place(r)), place(r)));
                let ahead = on(0).max_by(|a, b| a.0.total_cmp(&b.0));
                let against = on(1).min_by(|a, b| a.0.total_cmp(&b.0));
                if let (Some(a), Some(b)) = (ahead, against) { self.fronts.push(Front { at: tick, lane, share: (a.0 + b.0) / 2.0, place: [(a.1[0] + b.1[0]) / 2.0, (a.1[1] + b.1[1]) / 2.0] }) }
            }
        }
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
