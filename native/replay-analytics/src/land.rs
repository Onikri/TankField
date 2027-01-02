//! What goes on beside the fights, for the client to show over the match (holo.rs): where the waves of every lane meet and which way that place
//! moves, what experience lay there and who took it, for how long a wave was held at one's own towers and what that cost the others, when each
//! camp was taken and when its mercenaries stood there again, and when the events of the map begin.
use crate::context::*;
use crate::source::Born;
use crate::recording::{index, Front};
use crate::telemetry::*;
use serde::{Deserialize, Serialize};

/// A second without two waves on the lane.
pub const NOBODY: [i16; 2] = [-1; 2];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Way { pub name: String, /// where the sides' minions of this lane are born
    pub ends: [[f32; 2]; 2], /// x and y in tenths of a cell where the two waves meet, once a second from `Land::first` on; -1: they do not
    pub meets: Vec<[i16; 2]>, /// how far that is along the lane, in thousandths: 0 at the first side's own end, 1000 at the other's
    pub shares: Vec<i16> }
/// A minion's experience for a side. `by`: 0 when nobody took it, then `until` is when it was gone. A hero's last hit gives it at once: such one
/// never lay on the ground, `until` is `at`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Orb { pub at: u32, pub until: u32, pub team: u8, /// 255: of no lane
    pub lane: u8, pub place: [f32; 2], pub xp: f32, pub by: u8 }
/// A side held the meeting of the waves within the reach of its own towers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Freeze { pub from: u32, pub until: u32, pub team: u8, pub lane: u8, pub place: [f32; 2], /// of the other side in that time: experience left on the ground, and all there was
    pub lost: f32, pub all: f32 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Camp { pub place: [f32; 2], pub kind: String, /// from when to when its mercenaries stood there
    pub there: Vec<[u32; 2]>, /// when it was taken, by which side
    pub taken: Vec<(u32, u8)> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Land {
    /// The loop of the first second of the lanes.
    pub first: u32,
    pub lanes: Vec<Way>, pub orbs: Vec<Orb>, pub freezes: Vec<Freeze>, pub camps: Vec<Camp>,
    /// The events of the map; `begins`: whether the map tells when one begins, else it is when one ends.
    pub goals: Vec<u32>, pub begins: bool,
}

/// The minions a hero of the other side had the last hit of.
fn hits<'a>(c: &'a Context) -> impl Iterator<Item = Orb> + 'a {
    let rec = c.rec;
    rec.source.game.units.iter().filter_map(move |u| {
        let ((at, place), lane, team) = (u.gone?, rec.lane(u.tag)?, rec.team(u.killer)?);
        (index(u.killer).is_some() && team != u.player - 11).then(|| Orb { at, until: at, team: team + 1, lane: lane as u8, place, xp: minion_worth(rec.gates(), at), by: u.killer })
    })
}
/// The waves meet within the reach of a side's own standing tower for longer than from wave to wave.
pub fn freezes(c: &Context) -> Vec<Freeze> {
    let rec = c.rec;
    let mut out = Vec::new();
    for lane in 0..rec.lanes.len() {
        let fronts: Vec<&Front> = rec.fronts.iter().filter(|f| f.lane == lane && f.at >= rec.gates()).collect();
        for team in 0..2u8 {
            let at_home = |f: &Front| rec.structures.iter().any(|s| s.team == team && s.range > 0.0 && s.stands(f.at) && far(s.place, f.place) <= s.range);
            let mut spans: Vec<(Tick, Tick, [f32; 2])> = Vec::new();
            for f in fronts.iter().filter(|f| at_home(f)) {
                match spans.last_mut() { Some(last) if f.at <= last.1 + ticks(5.0) => last.1 = f.at, _ => spans.push((f.at, f.at, f.place)) }
            }
            for (from, until, place) in spans.into_iter().filter(|s| s.1 - s.0 >= ticks(c.set.freeze)) {
                let there = c.globes.iter().filter(|g| g.team == 1 - team && g.lane == Some(lane) && (from..=until).contains(&g.at));
                let (mut lost, mut all) = (0.0, 0.0);
                for g in there { all += g.xp; if g.taken.is_none() { lost += g.xp } }
                all += hits(c).filter(|o| o.team == 2 - team && o.lane == lane as u8 && (from..=until).contains(&o.at)).map(|o| o.xp).sum::<f32>();
                out.push(Freeze { from, until, team: team + 1, lane: lane as u8, place, lost, all });
            }
        }
    }
    out.sort_by_key(|f| (f.from, f.lane, f.team));
    out
}
pub fn land(c: &Context) -> Land {
    let (rec, game) = (c.rec, &c.rec.source.game);
    let first = rec.first.div_ceil(SECOND) * SECOND;
    let seconds = (rec.end().saturating_sub(first)).div_ceil(SECOND) as usize;
    let mut lanes: Vec<Way> = rec.lanes.iter().map(|l| Way { name: l.name.clone(), ends: l.ends, meets: vec![NOBODY; seconds], shares: vec![-1; seconds] }).collect();
    for f in rec.fronts.iter().filter(|f| f.at >= first) {
        let k = ((f.at - first) / SECOND) as usize;
        if k < seconds { (lanes[f.lane].meets[k], lanes[f.lane].shares[k]) = (f.place.map(|v| (v * 10.0).round() as i16), (f.share * 1000.0).round() as i16) }
    }
    // when one that nobody took was gone
    let gone = |g: &Globe| game.units.iter().find(|u| u.kind == GLOBE && u.at == g.at && u.player == 11 + g.team && u.place == g.place).and_then(|u| u.gone).map_or(rec.end(), |x| x.0);
    let orbs = c.globes.iter().map(|g| Orb { at: g.at, until: g.taken.map_or_else(|| gone(g), |t| t.0), team: g.team + 1, lane: g.lane.map_or(255, |l| l as u8), place: g.place, xp: (g.xp * 10.0).round() / 10.0, by: g.taken.map_or(0, |t| t.1) });
    let mut orbs: Vec<Orb> = orbs.chain(hits(c)).collect();
    orbs.sort_by_key(|o| o.at);
    Land { first, lanes, orbs, freezes: freezes(c), camps: camps(c), goals: c.objectives.iter().map(|o| o.0).collect(), begins: c.begins }
}
fn camps(c: &Context) -> Vec<Camp> {
    let (rec, game) = (c.rec, &c.rec.source.game);
    let taken: Vec<(u32, u8, i32, &str)> = game.named("JungleCampCapture").map(|s| (s.at, s.number("TeamID") as u8, s.number("CampID") as i32, s.text("CampType"))).collect();
    let all: Vec<(i32, [f32; 2], &str)> = game.named("JungleCampInit").map(|s| (s.number("CampID") as i32, s.place(), s.text("CampType"))).collect();
    // who guards a camp is of the kind "Creep" in the game's data and belongs to neither side; he is there from his birth till the camp is taken,
    // also when he himself has fallen: it can be taken then
    let guards = |u: &&Born| index(u.player).is_none() && !matches!(u.player, 11 | 12) && rec.source.catalog.units.get(&u.kind).is_some_and(|k| k.has("Creep"));
    let mut spans: Vec<Vec<[u32; 2]>> = vec![Vec::new(); all.len()];
    // the game names a camp's kind when it is taken; one that never was is of the kind of another one with the same guards
    let mut who = vec![""; all.len()];
    for u in game.units.iter().filter(guards) {
        let near = |k: &usize| far(all[*k].1, u.place);
        // not one that the map puts elsewhere
        let Some(k) = (0..all.len()).min_by(|a, b| near(a).total_cmp(&near(b))).filter(|k| near(k) < 12.0) else { continue };
        let falls = taken.iter().filter(|t| t.2 == all[k].0 && t.0 > u.at).map(|t| t.0).min();
        who[k] = u.kind.as_str();
        spans[k].push([u.at, falls.or(u.gone.map(|x| x.0)).unwrap_or(rec.end())]);
    }
    let kinds: Vec<&str> = all.iter().map(|(id, _, kind)| if kind.is_empty() { taken.iter().find(|t| t.2 == *id).map_or("", |t| t.3) } else { kind }).collect();
    all.iter().enumerate().zip(spans).map(|((k, (id, place, _)), mut spans)| {
        spans.sort_unstable();
        // those of one camp are one span
        let mut there: Vec<[u32; 2]> = Vec::new();
        for s in spans { match there.last_mut() { Some(last) if s[0] <= last[1] => last[1] = last[1].max(s[1]), _ => there.push(s) } }
        let own: Vec<(u32, u8)> = taken.iter().filter(|t| t.2 == *id).map(|t| (t.0, t.1)).collect();
        let kind = if kinds[k].is_empty() { (0..all.len()).find(|o| who[*o] == who[k] && !kinds[*o].is_empty()).map_or("", |o| kinds[o]) } else { kinds[k] };
        Camp { place: *place, kind: kind.to_owned(), there, taken: own }
    }).collect()
}
impl Land {
    fn second(&self, now: f32) -> Option<usize> { (now >= self.first as f32).then(|| ((now - self.first as f32) / SECOND as f32) as usize) }
    /// Where the waves of this lane meet now, between the seconds as well; none: there are not two.
    pub fn meets(&self, lane: usize, now: f32) -> Option<[f32; 2]> {
        let way = self.lanes.get(lane)?;
        let k = self.second(now)?;
        let at = |k: usize| way.meets.get(k).filter(|m| **m != NOBODY).map(|m| m.map(|v| v as f32 / 10.0));
        let (a, b) = (at(k)?, at(k + 1));
        let part = ((now - self.first as f32) / SECOND as f32).fract();
        // the first of a new wave: that is another place and no way there
        Some(b.filter(|b| far(a, *b) < 4.0).map_or(a, |b| [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part]))
    }
    /// How fast that place has moved over the last `over` seconds, in cells a second: above 0 towards the second side's end.
    pub fn pace(&self, lane: usize, now: f32, over: usize) -> Option<f32> {
        let way = self.lanes.get(lane)?;
        let k = self.second(now)?.min(way.meets.len().checked_sub(1)?);
        let (long, from) = (far(way.ends[0], way.ends[1]), k.saturating_sub(over));
        let known: Vec<(f32, f32)> = (from..=k).filter(|k| way.shares[*k] >= 0).map(|k| (k as f32, way.shares[k] as f32 / 1000.0 * long)).collect();
        // the slope of the straight line through them: one wave more or less moves its ends, not this
        if known.len() < over / 2 { return None }
        let n = known.len() as f32;
        let (x, y) = (known.iter().map(|p| p.0).sum::<f32>() / n, known.iter().map(|p| p.1).sum::<f32>() / n);
        let (up, down) = known.iter().fold((0.0, 0.0), |s, p| (s.0 + (p.0 - x) * (p.1 - y), s.1 + (p.0 - x) * (p.0 - x)));
        (down > 0.0).then(|| up / down)
    }
    /// Of a side on a lane (none: everywhere) from `from` to `now`: taken, and left on the ground.
    pub fn experience(&self, team: u8, lane: Option<u8>, from: f32, now: f32) -> [f32; 2] {
        let mut sum = [0.0; 2];
        for o in self.orbs.iter().filter(|o| o.team == team && lane.is_none_or(|l| o.lane == l) && (from..=now).contains(&(o.until as f32))) { sum[(o.by == 0) as usize] += o.xp }
        sum
    }
    pub fn frozen(&self, lane: u8, now: f32) -> Option<&Freeze> { self.freezes.iter().find(|f| f.lane == lane && (f.from as f32..=f.until as f32).contains(&now)) }
}
impl Camp {
    /// Its mercenaries stand there; else when they will, in loops from now. None: not any more in this match.
    pub fn stands(&self, now: f32) -> bool { self.there.iter().any(|s| s[0] as f32 <= now && now < s[1] as f32) }
    pub fn comes(&self, now: f32) -> Option<f32> { self.there.iter().map(|s| s[0] as f32).find(|at| *at > now).map(|at| at - now) }
    pub fn last(&self, now: f32) -> Option<(u32, u8)> { self.taken.iter().copied().filter(|t| t.0 as f32 <= now).last() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lane(shares: &[i16]) -> Land {
        let meets = shares.iter().map(|s| if *s < 0 { NOBODY } else { [*s, 0] }).collect();
        Land { lanes: vec![Way { name: String::new(), ends: [[0.0; 2], [100.0, 0.0]], meets, shares: shares.to_vec() }], ..Land::default() }
    }
    #[test]
    fn the_place_moves_with_its_pace() {
        // a cell a second towards the second side
        let land = lane(&(0..20).map(|k| 400 + 10 * k).collect::<Vec<_>>());
        assert!((land.pace(0, 19.0 * SECOND as f32, 10).unwrap() - 1.0).abs() < 1e-3);
        assert_eq!(land.meets(0, 1.5 * SECOND as f32), Some([41.5, 0.0]));
    }
    #[test]
    fn no_wave_no_place() {
        let land = lane(&[-1; 20]);
        assert_eq!((land.pace(0, 160.0, 10), land.meets(0, 160.0)), (None, None));
    }
    #[test]
    fn a_camp_comes_again() {
        let camp = Camp { there: vec![[0, 100], [400, 900]], taken: vec![(100, 2)], ..Camp::default() };
        assert!(camp.stands(50.0) && !camp.stands(100.0) && camp.stands(400.0));
        assert_eq!((camp.comes(100.0), camp.comes(900.0), camp.last(150.0), camp.last(50.0)), (Some(300.0), None, Some((100, 2)), None));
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
