//! What several modules need of the whole match, once: the fights, the events of the map, the ground, the experience of every globe.
use crate::recording::*;
use crate::source::Hero;
use crate::telemetry::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What neither the data nor the match says: windows and borders, from the task for this program. They stand in every report.
#[derive(Clone, Debug)]
pub struct Settings {
    pub fight_pause: f32, pub focus_window: f32, pub clutch_window: f32, pub vision_before: f32, pub chain_gap: [f32; 2], pub idle_window: f32,
    pub click_apart: f32, pub click_window: f32, pub late_minute: f32, pub low_mana: f32, pub well_before: [f32; 2], pub around: f32, pub freeze: f32, pub answer: [f32; 2], pub turn: f32,
    /// After a fight without dead: how long what it gave is looked at; from how many seconds of dead enemies on something could be taken.
    pub after_window: f32, pub after_room: f32,
    /// What a press may still do after it, how soon a death counts as its doing, how far a better moment is looked for, how old a blow may be that tells the armor, from which missing share of life on one is worth healing, at which share left one is on the brink.
    pub press_window: f32, pub kill_window: f32, pub moment_window: f32, pub armor_window: f32, pub hurt: f32, pub brink: f32,
    /// How long a hero has to have been beside mercenaries to have gone with them, which share of what they lost he must have taken off to have been their defender.
    pub escort: f32, pub defends: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self { fight_pause: 6.0, focus_window: 2.0, clutch_window: 2.0, vision_before: 30.0, chain_gap: [0.1, 1.0], idle_window: 6.0, click_apart: 1.0, click_window: 0.5, late_minute: 18.0, low_mana: 0.4, well_before: [30.0, 50.0], around: 10.0, freeze: 30.0, answer: [0.1, 2.0], turn: 45.0, after_window: 30.0, after_room: 30.0, press_window: 15.0, kill_window: 4.0, moment_window: 5.0, armor_window: 10.0, hurt: 0.3, brink: 0.3, escort: 5.0, defends: 0.05 }
    }
}
impl Settings {
    pub fn told(&self) -> BTreeMap<String, f64> {
        [("fight_pause_s", self.fight_pause), ("focus_window_s", self.focus_window), ("clutch_window_s", self.clutch_window), ("vision_before_objective_s", self.vision_before), ("chain_gap_from_s", self.chain_gap[0]),
            ("chain_gap_to_s", self.chain_gap[1]), ("idle_window_s", self.idle_window), ("spam_click_cells", self.click_apart), ("spam_click_s", self.click_window), ("late_game_minute", self.late_minute),
            ("low_mana_share", self.low_mana), ("well_before_from_s", self.well_before[0]), ("well_before_to_s", self.well_before[1]), ("around_cells", self.around), ("freeze_s", self.freeze), ("answer_from_s", self.answer[0]), ("answer_to_s", self.answer[1]), ("answer_turn_degrees", self.turn),
            ("after_window_s", self.after_window), ("after_room_s", self.after_room), ("press_window_s", self.press_window), ("press_kill_s", self.kill_window), ("press_moment_s", self.moment_window), ("armor_window_s", self.armor_window), ("hurt_share", self.hurt), ("brink_share", self.brink), ("camp_escort_s", self.escort), ("camp_defender_share", self.defends)]
            .into_iter().map(|(k, v)| (k.to_owned(), crate::report::round(v as f64))).collect()
    }
}
pub fn ticks(seconds: f32) -> Tick { (seconds * SECOND as f32).round() as Tick }
pub fn seconds(ticks: impl Into<f64>) -> f64 { ticks.into() / SECOND as f64 }

/// Heroes who hurt or held each other without a longer pause.
#[derive(Clone, Debug, Default)]
pub struct Clash { pub from: Tick, pub until: Tick, pub place: [f32; 2], pub players: BTreeSet<PlayerId>, pub damage: Vec<usize>, pub deaths: Vec<(Tick, PlayerId)> }
impl Clash {
    pub fn of(&self, rec: &Recording, team: u8) -> Vec<PlayerId> { self.players.iter().copied().filter(|p| rec.team(*p) == Some(team)).collect() }
    /// Three and more of each side.
    pub fn large(&self, rec: &Recording) -> bool { (0..2).all(|t| self.of(rec, t).len() >= 3) }
}
/// A globe that lay on the ground: for whom, of which lane, what it was worth, who took it.
#[derive(Clone, Copy, Debug)]
pub struct Globe { pub at: Tick, pub team: u8, pub lane: Option<usize>, pub xp: f32, pub place: [f32; 2], pub taken: Option<(Tick, PlayerId)> }

pub struct Context<'a> {
    pub rec: &'a Recording<'a>, pub set: Settings, pub clashes: Vec<Clash>,
    /// The events of the map that begin something, and all of them.
    pub objectives: Vec<(Tick, String)>, pub map_events: Vec<(Tick, String)>,
    /// Whether the map tells when its event begins; else `objectives` are when one ends.
    pub begins: bool,
    pub globes: Vec<Globe>,
    /// 128 x 128 squares of 2 x 2 cells one can walk on, as they are when the match ends.
    pub ground: Vec<bool>,
}
/// The common scripts' own stat events (gamelib, supportlib, uilib, mapmechanicslib); the others are the map's.
pub fn is_common(name: &str) -> bool {
    const NAMES: [&str; 14] = ["LevelUp", "PlayerSpawned", "TalentChosen", "GatesOpen", "PlayerDeath", "TownStructureDeath", "PeriodicXPBreakdown", "GameStart", "PlayerInit", "TownStructureInit", "JungleCampInit", "JungleCampCapture", "RegenGlobePickedUp", "EndOfGameUpVotesCollected"];
    NAMES.contains(&name) || name.starts_with("EndOfGame") || (name.starts_with("Loot") && name.ends_with("Used"))
}
impl<'a> Context<'a> {
    pub fn new(rec: &'a Recording<'a>, set: Settings) -> Self {
        let game = &rec.source.game;
        let map_events: Vec<(Tick, String)> = game.stats.iter().filter(|s| !is_common(&s.name)).map(|s| (s.at, s.name.clone())).collect();
        let ground = rec.source.catalog.ground.iter().flat_map(|r| r.bytes().map(|b| b == b'1')).collect();
        let (objectives, begins) = begins(&map_events);
        let mut c = Self { rec, clashes: Vec::new(), objectives, begins, map_events, globes: Vec::new(), ground, set };
        c.clashes = c.fights();
        c.globes = c.experience();
        c
    }
    pub fn hero(&self, player: PlayerId) -> &Hero { &self.rec.source.game.heroes[player as usize - 1] }
    pub fn name(&self, player: PlayerId) -> &str { &self.hero(player).name }
    pub fn free(&self, at: [f32; 2]) -> bool { at[0] >= 0.0 && at[1] >= 0.0 && at[0] < 256.0 && at[1] < 256.0 && self.ground.get(at[1] as usize / 2 * 128 + at[0] as usize / 2).copied().unwrap_or(false) }
    /// The first order of a hero that answers something at `t`: not sooner than one can (that one was on its way already), and it changes what
    /// the hero did: another way than it went, or, `at` an enemy, something done to that one.
    pub fn answer(&self, player: PlayerId, t: Tick, until: Tick, at: Option<PlayerId>) -> Option<(Tick, [f32; 2])> {
        let rec = self.rec;
        let from = rec.commands.partition_point(|x| x.0 < t + ticks(self.set.answer[0]));
        let went = rec.hero(player, t).v;
        rec.commands[from..].iter().take_while(|x| x.0 <= until.min(rec.end() - 1)).filter(|x| x.1 == player).find_map(|x| {
            let crate::source::Input::Order { point, unit, ability } = &x.2 else { return None };
            let point = (*point)?;
            let me = rec.hero(player, x.0).at;
            let way = [point[0] - me[0], point[1] - me[1]];
            if let Some(e) = at { let e = rec.hero(e, x.0); if *unit == Some(e.tag) || ability.is_some() && far(point, e.at) <= 3.0 { return Some((x.0, way)) } }
            let turn = (went[0] * way[1] - went[1] * way[0]).atan2(went[0] * way[0] + went[1] * way[1]).to_degrees().abs();
            ((went == [0.0; 2] || turn >= self.set.turn) && way != [0.0; 2]).then_some((x.0, way))
        })
    }
    /// What the hero sees around itself, from its data.
    pub fn sight(&self, player: PlayerId) -> f32 { self.rec.unit_kind(player).map_or(0.0, |k| k.sight) }
    pub fn sees(&self, team: u8, tick: Tick, at: [f32; 2]) -> bool {
        let k = self.rec.sight.partition_point(|s| s.0 <= tick);
        if k == 0 || at[0] < 0.0 || at[1] < 0.0 || at[0] >= 256.0 || at[1] >= 256.0 { return false }
        self.rec.sight[k - 1].1[team as usize][at[1] as usize / 2] >> (at[0] as usize / 2) & 1 != 0
    }
    pub fn in_clash(&self, player: PlayerId, tick: Tick) -> Option<&Clash> { self.clashes.iter().find(|c| c.from <= tick && tick <= c.until && c.players.contains(&player)) }
    pub fn fighting(&self, player: PlayerId, tick: Tick) -> bool { self.in_clash(player, tick).is_some() }

    fn fights(&self) -> Vec<Clash> {
        let (rec, pause) = (self.rec, ticks(self.set.fight_pause));
        let enemies = |a: PlayerId, b: PlayerId| matches!((index(a), index(b)), (Some(_), Some(_))) && rec.team(a) != rec.team(b);
        // loop, who, whom, the blow, where
        let mut events: Vec<(Tick, PlayerId, PlayerId, Option<usize>, [f32; 2])> = rec.damage.iter().enumerate().filter(|(_, d)| d.amount + d.absorbed > 0.0 && d.hero && enemies(d.player, d.victim_player))
            .map(|(k, d)| (d.tick, d.player, d.victim_player, Some(k), d.place)).collect();
        events.extend(rec.control.iter().filter(|c| enemies(c.source, c.target)).map(|c| (c.start, c.source, c.target, None, rec.hero(c.target, c.start).at)));
        events.sort_by_key(|e| e.0);
        struct Open { clash: Clash, last: BTreeMap<PlayerId, Tick>, sum: [f64; 2], n: f64 }
        let (mut open, mut done) = (Vec::<Open>::new(), Vec::<Clash>::new());
        let close = |o: Open| { let mut c = o.clash; c.place = [(o.sum[0] / o.n) as f32, (o.sum[1] / o.n) as f32]; c };
        for (t, a, b, blow, at) in events {
            let (gone, still): (Vec<_>, Vec<_>) = open.into_iter().partition(|o| o.clash.until + pause < t);
            done.extend(gone.into_iter().map(close));
            let (with, rest): (Vec<_>, Vec<_>) = still.into_iter().partition(|o| [a, b].iter().any(|p| o.last.get(p).is_some_and(|l| l + pause >= t)));
            open = rest;
            let mut all = Open { clash: Clash { from: t, ..Clash::default() }, last: BTreeMap::new(), sum: [0.0; 2], n: 0.0 };
            for o in with {
                all.clash.from = all.clash.from.min(o.clash.from);
                all.clash.players.extend(o.clash.players);
                all.clash.damage.extend(o.clash.damage);
                for (p, l) in o.last { let e = all.last.entry(p).or_insert(l); *e = (*e).max(l) }
                all.sum = [all.sum[0] + o.sum[0], all.sum[1] + o.sum[1]];
                all.n += o.n;
            }
            all.clash.until = t;
            all.clash.players.extend([a, b]);
            all.clash.damage.extend(blow);
            all.last.extend([(a, t), (b, t)]);
            all.sum = [all.sum[0] + at[0] as f64, all.sum[1] + at[1] as f64];
            all.n += 1.0;
            open.push(all);
        }
        done.extend(open.into_iter().map(close));
        let deaths: Vec<_> = rec.deaths().collect();
        for c in &mut done {
            c.damage.sort_unstable();
            c.deaths = deaths.iter().filter(|d| c.players.contains(&d.1) && c.from <= d.0 && d.0 <= c.until + pause).map(|d| (d.0, d.1)).collect();
            // who healed one of them meanwhile was there
            let own = c.players.clone();
            c.players.extend(rec.heals.iter().filter(|h| (c.from..=c.until).contains(&h.tick) && h.amount > 0.0 && index(h.player).is_some() && own.contains(&h.target_player) && far(rec.hero(h.player, h.tick).at, h.place) <= self.sight(h.player)).map(|h| h.player));
        }
        done.retain(|c| (0..2).all(|t| c.of(rec, t).len() >= 2) || !c.deaths.is_empty());
        done.sort_by_key(|c| (c.from, c.until));
        done
    }
    /// Whose minion left the globe and of which lane it was: the one of the other side that died there in that loop.
    fn experience(&self) -> Vec<Globe> {
        let (rec, game) = (self.rec, &self.rec.source.game);
        let mut dead = HashMap::<(Tick, u8), Vec<_>>::new();
        for u in game.units.iter().filter(|u| matches!(u.player, 11 | 12) && u.kind != GLOBE) { if let Some((at, p)) = u.gone { dead.entry((at, u.player)).or_default().push((u.tag, p)) } }
        let all: Vec<Globe> = game.units.iter().filter(|u| u.kind == GLOBE && matches!(u.player, 11 | 12)).filter_map(|g| {
            let from = dead.get(&(g.at, 23 - g.player))?.iter().min_by(|a, b| far(a.1, g.place).total_cmp(&far(b.1, g.place)))?;
            let team = g.player - 11;
            let taken = g.gone.filter(|x| x.0 < g.at + 96).and_then(|x| {
                let near = rec.of_team(team).filter(|p| rec.hero(*p, x.0).alive).min_by(|a, b| far(rec.hero(*a, x.0).at, g.place).total_cmp(&far(rec.hero(*b, x.0).at, g.place)))?;
                Some((x.0, near))
            });
            Some(Globe { at: g.at, team, lane: rec.lane(from.0), xp: minion_worth(rec.gates(), taken.map_or(g.at, |t| t.0)), place: g.place, taken })
        }).collect();
        all
    }
}
/// The events that begin something. The scripts name them so: "...Spawned", "... Started", "... Start", or "XActivated" where there is an
/// "XCaptured". A map without such tells only the ends (`false`): then those are what there is.
fn begins(all: &[(Tick, String)]) -> (Vec<(Tick, String)>, bool) {
    let starts = |n: &str| n.ends_with("Spawned") || n.ends_with(" Started") || n.ends_with(" Start") || n.strip_suffix("Activated").is_some_and(|x| all.iter().any(|e| e.1 == format!("{x}Captured")));
    let mut out: Vec<(Tick, String)> = all.iter().filter(|e| starts(&e.1)).cloned().collect();
    let told = !out.is_empty();
    if let (false, Some(first)) = (told, all.first()) { out = all.iter().filter(|e| e.1 == first.1).cloned().collect() }
    out.dedup_by(|b, a| b.0 < a.0 + ticks(30.0));
    (out, told)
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
