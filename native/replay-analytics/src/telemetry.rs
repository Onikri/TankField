//! The match, loop after loop: `drive` reads the streams once and tells a sink what happens. Which sink it is, is known when the program is
//! built: with `NoopSink` every call is an empty function and goes away.
use crate::source::*;
use hots_hsim::{HsimReader, UnitRecord};
use std::collections::HashMap;

pub type Tick = u32;
pub type PlayerId = u8;
/// Loops a second (the engine's own).
pub const SECOND: u32 = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct GameCommand { pub input: Input }
#[derive(Clone, Debug)]
pub struct DamageEvent { pub tick: Tick, /// the victim is one of the ten itself, not something of its
    pub hero: bool, pub victim: u32, pub victim_player: PlayerId, pub source: u32, pub player: PlayerId, pub effect: u32, pub amount: f32, pub attempted: f32, pub absorbed: f32, /// what a shield on the victim took of it: shields are behaviors, a hero's own state has none
    pub shield: f32, pub killed: bool, pub xp: f32, pub place: [f32; 2] }
#[derive(Clone, Debug)]
pub struct HealEvent { pub tick: Tick, pub hero: bool, pub target: u32, pub target_player: PlayerId, pub source: u32, pub player: PlayerId, pub effect: u32, pub amount: f32, pub attempted: Option<f32>, pub place: [f32; 2] }
/// A behavior that takes something from a hero, put on by an enemy.
#[derive(Clone, Debug)]
pub struct CrowdControlEvent { pub start: Tick, pub end: Tick, pub target: PlayerId, pub source: PlayerId, pub behavior: String, pub kinds: Vec<String> }
/// A globe nobody took: whose side it was for.
#[derive(Clone, Debug)]
pub struct XpExpiredEvent { pub tick: Tick, pub team: u8, pub place: [f32; 2], pub unit: usize }
/// What an effect did that a talent of its owner is needed for.
#[derive(Clone, Debug)]
pub struct TalentAttributionEvent { pub tick: Tick, pub player: PlayerId, pub talent: String, pub damage: f32, pub heal: f32 }

#[derive(Clone, Copy, Debug, Default)]
pub struct HeroState {
    pub here: bool, pub alive: bool, pub tag: u32, pub at: [f32; 2], pub v: [f32; 2], pub life: f32, pub life_max: f32, pub shield: f32,
    pub energy: f32, pub energy_max: f32, pub level: u16, /// of the whole side: the game's own count
    pub xp: f32, pub order: Option<Order>, pub arms: Arms,
    /// Whether the other side sees the ground it stands on.
    pub seen: bool,
}
pub struct WorldState<'a> { pub tick: Tick, pub units: &'a [UnitRecord], pub index: &'a HashMap<u32, usize>, pub heroes: &'a [HeroState; 10], pub facts: &'a Facts, pub changes: &'a [(u32, Change)], pub fight: &'a CombatReader, pub types: &'a HashMap<u32, String> }
impl WorldState<'_> {
    pub fn unit(&self, tag: u32) -> Option<&UnitRecord> { self.index.get(&tag).map(|k| &self.units[*k]) }
    pub fn kind(&self, r: &UnitRecord) -> &str { self.types.get(&r.type_id).map_or("", String::as_str) }
}

pub trait TelemetrySink {
    fn on_tick_start(&mut self, _tick: Tick, _world: &WorldState) {}
    fn on_command(&mut self, _tick: Tick, _player: PlayerId, _cmd: &GameCommand) {}
    fn on_damage(&mut self, _event: &DamageEvent) {}
    fn on_heal(&mut self, _event: &HealEvent) {}
    fn on_cc_applied(&mut self, _event: &CrowdControlEvent) {}
    fn on_xp_orb_expired(&mut self, _event: &XpExpiredEvent) {}
    fn on_talent_effect(&mut self, _event: &TalentAttributionEvent) {}
    fn on_tick_end(&mut self, _tick: Tick, _world: &WorldState) {}
}
/// Hears nothing.
pub struct NoopSink;
impl TelemetrySink for NoopSink {}

pub fn alive(r: &UnitRecord) -> bool { r.flags & 0x0600 == 0 }
pub fn place(r: &UnitRecord) -> [f32; 2] { [cells(r.x), cells(r.y)] }
pub fn far(a: [f32; 2], b: [f32; 2]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() }
/// libMapM / ExperienceGlobeTimedLife.Duration: a globe lies 6 s.
const GLOBE_LIFE: u32 = 96;
pub const GLOBE: &str = "ExperienceGlobeMinion";
/// What any lane minion is worth, whether its globe is taken or a hero has the last hit, which gives the same at once and leaves no globe:
/// effectdata.xml, ExperienceAcquiredMinions.XP = 80; libGame ExperienceGlobeScaling adds 2 every time the scaling timer ends, 60 s from the gates.
pub fn minion_worth(gates: Tick, at: Tick) -> f32 { 80.0 + 2.0 * (at.saturating_sub(gates) / (60 * SECOND)) as f32 }
/// The categories that stop a hero from acting; slows and blinds do not.
pub const HARD: [&str; 12] = ["Stun", "DebuffStasis", "KnockedOut", "Sleeping", "TimeStop", "Fear", "Taunt", "MindControl", "Polymorph", "DebuffRoot", "DebuffSilence", "PushOrPull"];

pub struct Source { pub files: Files, pub game: Game, pub catalog: Catalog, pub types: HashMap<u32, String>, /// this match is one that went another way than the replay (lived.rs)
    pub cut: Option<Cut> }
/// What the engine wrote once for the whole match: the data of its heroes and the names of the kinds of units.
pub(crate) fn beside(files: &Files) -> Result<(Catalog, HashMap<u32, String>)> {
    let read = |end: &str| std::fs::read(files.beside(end)).map_err(|e| format!("{end}: {e}"));
    let catalog = serde_json::from_slice(&read(".catalog.json")?).map_err(|e| format!("данные матча: {e}"))?;
    let types: HashMap<String, String> = serde_json::from_slice(&read(".types.json")?).map_err(|e| format!("типы юнитов: {e}"))?;
    Ok((catalog, types.into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect()))
}
impl Source {
    pub fn open(files: Files) -> Result<Self> {
        let (catalog, types) = beside(&files)?;
        let game = Game::read(&files.replay, &schema()?)?;
        if game.heroes.len() != 10 { return Err(format!("в реплее героев: {}, а не 10", game.heroes.len())) }
        Ok(Self { types, files, game, catalog, cut: None })
    }
    pub fn team(&self, player: PlayerId) -> Option<u8> {
        match player { 1..=10 => self.game.heroes.iter().find(|h| h.place == player).map(|h| h.team), 11 => Some(0), 12 => Some(1), _ => None }
    }
}

/// The whole match to the fall of the core, or its loops up to `until`.
pub fn drive<S: TelemetrySink>(source: &Source, sink: &mut S, until: Option<Tick>) -> Result<Tick> {
    let mut frames = HsimReader::new(source.files.stream("", source.cut.as_ref())?).map_err(|e| e.to_string())?;
    let mut facts = FactsReader::new(source.files.stream(".facts", source.cut.as_ref())?)?;
    let mut fight = CombatReader::new(source.files.stream(".combat", source.cut.as_ref())?)?;
    let owner: HashMap<u32, usize> = source.game.heroes.iter().enumerate().flat_map(|(k, h)| h.tags.iter().map(move |t| (*t, k))).collect();
    let hard: Vec<(&str, Vec<String>)> = source.catalog.behaviors.iter().filter_map(|(b, k)| { let k: Vec<String> = k.iter().filter(|c| HARD.contains(&c.as_str())).cloned().collect(); (!k.is_empty()).then_some((b.as_str(), k)) }).collect();
    let hard: HashMap<&str, Vec<String>> = hard.into_iter().collect();
    let mut globes: Vec<(u32, u8, usize)> = source.game.units.iter().enumerate()
        .filter(|(_, u)| u.kind == GLOBE && matches!(u.player, 11 | 12) && u.gone.map_or(source.game.end, |g| g.0) >= u.at + GLOBE_LIFE)
        .map(|(k, u)| (u.at + GLOBE_LIFE, u.player - 11, k)).collect();
    globes.sort_unstable();
    let talents: Vec<Vec<String>> = source.game.heroes.iter().map(|h| source.game.named("TalentChosen").filter(|s| s.number("PlayerID") as u8 == h.place).map(|s| s.text("PurchaseName").to_owned()).collect()).collect();
    // what of a hero's buttons happens only with a talent it has: on every way to that effect there is one it needs
    let needs: Vec<HashMap<&str, String>> = source.game.heroes.iter().zip(&talents).map(|(h, own)| {
        let mut all = HashMap::<&str, Vec<&String>>::new();
        for a in source.catalog.abilities.iter().filter(|a| a.unit == h.unit) { for (e, t) in &a.effects {
            match all.get_mut(e.as_str()) { Some(old) => old.retain(|o| t.contains(o)), None => { all.insert(e, t.iter().collect()); } }
        } }
        for (e, t) in &source.catalog.effect_talents { all.entry(e).or_insert_with(|| t.iter().collect()); }
        all.into_iter().filter_map(|(e, t)| Some((e, (*t.iter().find(|t| own.contains(t))?).clone()))).collect()
    }).collect();
    let (mut units, mut index, mut heroes) = (Vec::<UnitRecord>::new(), HashMap::new(), [HeroState::default(); 10]);
    let (mut changes, mut fights) = (Vec::new(), Vec::new());
    let (mut command, mut globe, mut last) = (0, 0, 0);
    while let Some(frame) = frames.next_frame().map_err(|e| e.to_string())? {
        let tick = frame.loop_index();
        if tick > until.unwrap_or(source.game.over) { break }
        last = tick;
        units.clear();
        index.clear();
        for r in frame.units_bytes().chunks_exact(64) { let r = UnitRecord::from_slice(r).map_err(|e| e.to_string())?; index.insert(r.tag, units.len()); units.push(r) }
        changes.clear();
        fights.clear();
        facts.advance(tick, &mut changes)?;
        fight.advance(tick, &mut fights)?;
        for (h, state) in source.game.heroes.iter().zip(&mut heroes) {
            let mut own = h.tags.iter().filter_map(|t| index.get(t)).map(|k| &units[*k]);
            let first = own.next();
            let Some(r) = first.filter(|r| alive(r)).or_else(|| own.find(|r| alive(r))).or(first) else { *state = HeroState { level: state.level, xp: state.xp, ..HeroState::default() }; continue };
            let f = facts.facts.units.get(&r.tag);
            let living = alive(r);
            *state = HeroState {
                here: true, alive: living, tag: r.tag, at: place(r), v: [cells(r.vx), cells(r.vy)],
                life: if living { cells(r.life_max - r.life_damage).max(0.0) } else { 0.0 }, life_max: cells(r.life_max), shield: cells(r.shield_max - r.shield_damage).max(0.0),
                energy: cells(r.energy), energy_max: cells(r.energy_max),
                level: f.map_or(state.level, |f| f.level), xp: f.map_or(state.xp, |f| cells(f.xp)), order: f.and_then(|f| f.orders.first().copied()),
                arms: fight.arms.get(&r.tag).copied().unwrap_or_default(), seen: fight.seen.get(&r.tag).copied().unwrap_or(true),
            };
        }
        let world = WorldState { tick, units: &units, index: &index, heroes: &heroes, facts: &facts.facts, changes: &changes, fight: &fight, types: &source.types };
        sink.on_tick_start(tick, &world);
        while let Some(c) = source.game.commands.get(command).filter(|c| c.at <= tick) { sink.on_command(c.at, c.player, &GameCommand { input: c.input.clone() }); command += 1 }
        for f in &fights {
            let where_is = |tag: u32| world.unit(tag).map_or([0.0; 2], place);
            let hero = |tag: u32| owner.get(&tag).map(|k| source.game.heroes[*k].place);
            let player_of = |tag: u32| hero(tag).or_else(|| world.unit(tag).map(|r| r.player)).unwrap_or(0);
            let (effect, player, damage, heal) = match f {
                Fight::Damage(d) => {
                    let e = DamageEvent { tick, hero: hero(d.victim).is_some(), victim: d.victim, victim_player: player_of(d.victim), source: d.source, player: d.player, effect: d.effect, amount: cells(d.amount), attempted: cells(d.attempted), absorbed: cells(d.absorbed), shield: cells(d.shield), killed: d.killed, xp: cells(d.xp), place: where_is(d.victim) };
                    sink.on_damage(&e);
                    (d.effect, d.player, e.amount + e.absorbed, 0.0)
                }
                Fight::Heal(h) if h.vital == 0 => {
                    let e = HealEvent { tick, hero: hero(h.target).is_some(), target: h.target, target_player: player_of(h.target), source: h.source, player: h.player, effect: h.effect, amount: cells(h.amount), attempted: h.attempted.map(cells), place: where_is(h.target) };
                    sink.on_heal(&e);
                    (h.effect, h.player, 0.0, e.amount)
                }
                Fight::Heal(_) => continue,
            };
            let Some(k) = source.game.heroes.iter().position(|h| h.place == player) else { continue };
            if let Some(t) = fight.effects.get(effect as usize).and_then(|e| needs[k].get(e.as_str())) { sink.on_talent_effect(&TalentAttributionEvent { tick, player, talent: t.clone(), damage, heal }) }
        }
        for (unit, change) in &changes {
            let (Change::BuffEnd { buff, .. }, Some(k)) = (change, owner.get(unit)) else { continue };
            let Some(kinds) = facts.facts.names.get(buff.name as usize).and_then(|n| hard.get(n.as_str())) else { continue };
            let target = &source.game.heroes[*k];
            if source.team(buff.caster).is_some_and(|t| t != target.team) {
                sink.on_cc_applied(&CrowdControlEvent { start: buff.since, end: tick, target: target.place, source: buff.caster, behavior: facts.facts.names[buff.name as usize].clone(), kinds: kinds.clone() });
            }
        }
        while let Some((at, team, unit)) = globes.get(globe).filter(|g| g.0 <= tick) { sink.on_xp_orb_expired(&XpExpiredEvent { tick: *at, team: *team, place: source.game.units[*unit].place, unit: *unit }); globe += 1 }
        sink.on_tick_end(tick, &world);
    }
    Ok(last)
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
