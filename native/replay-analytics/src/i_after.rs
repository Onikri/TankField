//! I. What a fight gave after itself: from its last blow until the last of the losers is back (at least `after_window`), but not into the next
//! large fight, what each side took from the map meanwhile, on what its living spent the time, and what the chance to win made of it.
use crate::context::*;
use crate::model::*;
use crate::recording::index;
use crate::report::*;
use crate::telemetry::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const M: Module = Module::After;

/// On what a second of a living hero went, in the order in which one goes before another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doing { Heroes, Structures, Event, Camp, Lane, Base, Road, Nothing }
impl Doing {
    pub const ALL: [Doing; 8] = [Doing::Heroes, Doing::Structures, Doing::Event, Doing::Camp, Doing::Lane, Doing::Base, Doing::Road, Doing::Nothing];
    pub fn title(self) -> &'static str { match self { Self::Heroes => "дрались", Self::Structures => "строения", Self::Event => "цель карты", Self::Camp => "лагерь", Self::Lane => "линия", Self::Base => "база", Self::Road => "дорога", Self::Nothing => "ничего" } }
}
/// What a side took in a stretch of the match.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Gain {
    pub kills: u32, pub structures: u32, /// of them forts and keeps, by the script's own word
    pub towns: u32, pub camps: Vec<String>, pub structure_damage: f64, pub xp: f64,
    /// Seconds of its living heroes, by `Doing`.
    pub spent: BTreeMap<String, f64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Worth {
    /// The fight, as in `Report::fights`, and the end of the time after it.
    pub from: u32, pub until: u32, pub end: u32, pub large: bool,
    /// Seconds times heroes the enemy was dead in that time, for each side: how much room there was.
    pub room: [f64; 2], pub deaths: [u32; 2],
    /// Of the first side, 0..1: when it began, at its last blow, at the end of the time.
    pub chance: [f64; 3],
    pub gains: [Gain; 2],
    /// The map's own events in that time, as its script names them.
    pub events: Vec<(u32, String)>,
}
impl Worth {
    /// What the fight and what the time after it brought a side, in the chance to win.
    pub fn brought(&self, team: usize) -> [f64; 2] { let s = if team == 0 { 1.0 } else { -1.0 }; [s * (self.chance[1] - self.chance[0]), s * (self.chance[2] - self.chance[1])] }
}

/// Every second of every hero: what it was at. A blow or a globe counts for the seconds around it.
pub struct Deeds { first: Tick, of: Vec<Vec<Doing>> }
impl Deeds {
    pub fn new(c: &Context) -> Self {
        let rec = c.rec;
        let kinds: HashMap<u32, &str> = rec.source.game.units.iter().map(|u| (u.tag, u.kind.as_str())).collect();
        let is = |tag: u32, what: &str| kinds.get(&tag).and_then(|k| rec.source.catalog.units.get(*k)).is_some_and(|k| k.has(what));
        let n = (rec.end() - rec.first) as usize / SECOND as usize + 1;
        let second = |t: Tick| (t.saturating_sub(rec.first) / SECOND) as usize;
        let around = (c.set.idle_window / 2.0).ceil() as usize;
        let mut of = vec![vec![Doing::Nothing; n]; 10];
        let mut mark = |p: PlayerId, t: Tick, what: Doing| if let Some(k) = index(p) { for s in second(t).saturating_sub(around)..=(second(t) + around).min(n - 1) { of[k][s] = of[k][s].min(what) } };
        for d in rec.damage.iter().filter(|d| d.amount + d.absorbed > 0.0) {
            if d.hero && index(d.victim_player).is_some() { if index(d.player).is_some() { mark(d.player, d.tick, Doing::Heroes); mark(d.victim_player, d.tick, Doing::Heroes) } continue }
            let what = if is(d.victim, "Structure") && matches!(d.victim_player, 11 | 12) { Doing::Structures }
                else if is(d.victim, "MapBoss") || is(d.victim, "MapCreature") { Doing::Event }
                else if !matches!(d.victim_player, 1..=12) && (is(d.victim, "Merc") || is(d.victim, "Creep")) { Doing::Camp }
                else if matches!(d.victim_player, 11 | 12) { Doing::Lane } else { continue };
            mark(d.player, d.tick, what);
        }
        for g in c.globes.iter().filter_map(|g| g.taken) { mark(g.1, g.0, Doing::Lane) }
        for (k, all) in of.iter_mut().enumerate() {
            let base = rec.team(k as u8 + 1).map(|t| rec.base(t));
            for (s, what) in all.iter_mut().enumerate().filter(|x| *x.1 == Doing::Nothing) {
                let h = &rec.at(rec.first + s as u32 * SECOND)[k];
                if base.is_some_and(|b| far(b, h.at) <= c.set.around) { *what = Doing::Base } else if h.v != [0.0; 2] { *what = Doing::Road }
            }
        }
        Self { first: rec.first, of }
    }
    pub fn at(&self, player: PlayerId, tick: Tick) -> Doing { self.of[player as usize - 1].get((tick.saturating_sub(self.first) / SECOND) as usize).copied().unwrap_or(Doing::Nothing) }
}

/// What both sides took from `from` (not itself) to `until`.
pub fn gains(c: &Context, deeds: &Deeds, from: Tick, until: Tick) -> [Gain; 2] {
    let (rec, game) = (c.rec, &c.rec.source.game);
    let mut out = [Gain::default(), Gain::default()];
    let within = |t: Tick| from < t && t <= until;
    for d in rec.deaths().filter(|d| within(d.0)) { if let Some(t) = rec.team(d.1) { out[1 - t as usize].kills += 1 } }
    for s in rec.structures.iter().filter(|s| within(s.gone)) { out[1 - s.team as usize].structures += 1 }
    for e in game.named("TownStructureDeath").filter(|e| within(e.at)) {
        if let Some(t) = game.named("TownStructureInit").find(|i| i.number("TownID") == e.number("TownID")).map(|i| i.number("Team") as usize).filter(|t| matches!(t, 1 | 2)) { out[2 - t].towns += 1 }
    }
    for e in game.named("JungleCampCapture").filter(|e| within(e.at)) { let t = e.number("TeamID") as usize; if matches!(t, 1 | 2) { out[t - 1].camps.push(e.text("CampType").to_owned()) } }
    let structures: std::collections::HashSet<u32> = rec.structures.iter().map(|s| s.tag).collect();
    for d in rec.damage.iter().filter(|d| within(d.tick) && structures.contains(&d.victim)) { if let Some(t) = rec.team(d.player) { out[t as usize].structure_damage += (d.amount + d.absorbed) as f64 } }
    let last = until.min(rec.end() - 1);
    for t in 0..2u8 {
        out[t as usize].xp = round((rec.xp(t, last) - rec.xp(t, from)).max(0.0) as f64);
        out[t as usize].structure_damage = out[t as usize].structure_damage.round();
        for p in rec.of_team(t) { for tick in (from..last).step_by(SECOND as usize) { if rec.hero(p, tick).alive { *out[t as usize].spent.entry(deeds.at(p, tick).title().to_owned()).or_default() += 1.0 } } }
    }
    out
}
/// The chance of the first side at a loop.
pub fn chance(c: &Context, model: &Model, story: &Story, at: Tick) -> f64 { let t = at.min(c.rec.end() - 1); model.chance(&story.features(t, Some((c.rec.xp(0, t) as f64, c.rec.xp(1, t) as f64)))) }

/// `end`: where the time after it ends when that is known already (the laboratory compares equal stretches).
pub fn worth(c: &Context, deeds: &Deeds, story: &Story, model: &Model, clash: &Clash, end: Option<Tick>) -> Worth {
    let rec = c.rec;
    let back = |d: &(Tick, PlayerId)| (d.0..rec.end()).find(|t| rec.hero(d.1, *t).alive).unwrap_or(rec.end());
    let returned = clash.deaths.iter().map(back).max().unwrap_or(0);
    let next = c.clashes.iter().filter(|o| o.from > clash.until && o.large(rec)).map(|o| o.from).min().unwrap_or(Tick::MAX);
    // who fell right after the last blow counted belongs to the fight
    let until = clash.deaths.iter().map(|d| d.0).max().unwrap_or(0).max(clash.until);
    let end = end.unwrap_or(returned.max(until + ticks(c.set.after_window)).min(next)).min(rec.end() - 1).max(until);
    let mut room = [0.0; 2];
    for t in until..end { for p in 1..=10u8 { let h = rec.hero(p, t); if h.here && !h.alive { if let Some(team) = rec.team(p) { room[1 - team as usize] += 1.0 / SECOND as f64 } } } }
    let chance = [clash.from.saturating_sub(1), until, end].map(|t| round(chance(c, model, story, t)));
    let deaths = [0u8, 1].map(|t| clash.deaths.iter().filter(|d| rec.team(d.1) == Some(t)).count() as u32);
    let events = c.map_events.iter().filter(|e| until < e.0 && e.0 <= end).cloned().collect();
    Worth { from: clash.from, until, end, large: clash.large(rec), room: room.map(round), deaths, chance, gains: gains(c, deeds, until, end), events }
}

pub fn tell(c: &Context, out: &mut Report) {
    let (rec, model) = (c.rec, Model::own());
    if model.matches == 0 { out.miss(M, "Что бой дал после себя", "Модель шанса на победу не обучена."); return }
    let (story, deeds) = (Story::of(&rec.source.game), Deeds::new(c));
    let all: Vec<Worth> = c.clashes.iter().filter(|x| x.large(rec) || !x.deaths.is_empty()).map(|x| worth(c, &deeds, &story, &model, x, None)).collect();
    // won: more of the others fell
    let won = |w: &Worth, t: usize| w.deaths[1 - t] > w.deaths[t];
    let side = |t: u8, f: &dyn Fn(&Worth, usize) -> Option<f64>| { let v: Vec<f64> = all.iter().filter_map(|w| f(w, t as usize)).collect(); mean(&v) };
    out.teams(M, Outline { id: "after_chance", title: "Что взяли после выигранных боёв", about: "На сколько процентных пунктов вырос шанс на победу от конца выигранного боя до возвращения последнего погибшего. Около нуля или ниже: бой выиграли, но ничего на него не купили.", unit: Unit::Percent, better: Better::More, main: true }, |t| side(t, &|w, t| won(w, t).then(|| 100.0 * w.brought(t)[1])));
    out.teams(M, Outline { id: "after_taken", title: "Выигранных боёв с добычей", about: "Доля выигранных боёв, после которых сторона успела сломать строение или взять лагерь, пока враги были мертвы.", unit: Unit::Percent, better: Better::More, main: false }, |t| side(t, &|w, t| won(w, t).then(|| if w.gains[t].structures > 0 || !w.gains[t].camps.is_empty() { 100.0 } else { 0.0 })));
    out.teams(M, Outline { id: "after_idle", title: "Время победителей без дела", about: "Доля времени живых героев после выигранного боя, которое ушло на дорогу, базу или ни на что.", unit: Unit::Percent, better: Better::Less, main: false }, |t| {
        let (mut idle, mut sum) = (0.0, 0.0);
        for w in all.iter().filter(|w| won(w, t as usize)) { for (k, v) in &w.gains[t as usize].spent { sum += v; if [Doing::Road, Doing::Base, Doing::Nothing].iter().any(|d| d.title() == k) { idle += v } } }
        percent(idle, sum)
    });
    for w in all.iter().filter(|w| w.large) {
        for t in 0..2usize {
            if !won(w, t) { continue }
            let (g, other) = (&w.gains[t], &w.gains[1 - t]);
            // much room, nothing taken: the time was there
            if g.structures > 0 || !g.camps.is_empty() || w.room[t] < c.set.after_room as f64 { continue }
            let mut spent: Vec<(&String, &f64)> = g.spent.iter().collect();
            spent.sort_by(|a, b| b.1.total_cmp(a.1));
            let sum: f64 = g.spent.values().sum::<f64>().max(1.0);
            let on = spent.iter().take(3).map(|(k, v)| format!("{k} {:.0} %", 100.0 * **v / sum)).collect::<Vec<_>>().join(", ");
            let lost = if other.structures > 0 || !other.camps.is_empty() { format!(" Враг за это время взял строений {}, лагерей {}.", other.structures, other.camps.len()) } else { String::new() };
            out.moments.push(Moment { id: "fight_unspent".into(), module: M, at: w.until, until: w.end, team: t as u8 + 1, players: rec.of_team(t as u8).filter(|p| rec.hero(*p, w.until).alive).collect(), place: None, title: "Выиграли бой и ничего не взяли".into(),
                detail: format!("Враги были мертвы {:.0} с, {} на {}. Ни строения, ни лагеря. Время ушло: {on}.{lost}", seconds(w.end - w.until), w.deaths[1 - t], w.deaths[t]), weight: round(w.room[t]), values: [("chance_after_fight".to_owned(), round(100.0 * w.brought(t)[0])), ("chance_after_time".to_owned(), round(100.0 * w.brought(t)[1])), ("room_s".to_owned(), w.room[t])].into() });
        }
    }
    out.worth = all;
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
