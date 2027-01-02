//! F. Tempo: staying too long, dying one by one, levels ahead, coming whole to an event of the map, what each side got for it.
use crate::context::*;
use crate::report::*;
use crate::telemetry::*;
use std::collections::BTreeMap;

const M: Module = Module::Tempo;

pub fn tell(c: &Context, out: &mut Report) {
    overstay(c, out);
    staggered(c, out);
    tiers(c, out);
    resets(c, out);
    trades(c, out);
}
/// After a kill the hero may stay on the other half until the dead are back: alive again and ridden from their base to where it stands.
fn overstay(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let mut over = [0.0f64; 10];
    let bases = [rec.base(0), rec.base(1)];
    // how fast the ten ride: what they could do in the fastest tenth of their way
    let ride = |p: PlayerId| { let mut v: Vec<f32> = (rec.gates()..rec.end()).step_by(16).map(|t| rec.hero(p, t)).filter(|h| h.alive && h.v != [0.0; 2]).map(|h| h.arms.speed).collect(); v.sort_by(f32::total_cmp); v.get(v.len() * 9 / 10).copied().unwrap_or(4.4) };
    let rides: Vec<f32> = (1..=10u8).map(ride).collect();
    let spans: Vec<Vec<(Tick, Tick)>> = (1..=10u8).map(|p| rec.dead_spans(p)).collect();
    for team in 0..2u8 {
        for p in rec.of_team(team) {
            let mut t = rec.gates();
            while t < rec.end() {
                // an enemy is dead now and the hero is over there
                let dead: Vec<(PlayerId, Tick)> = rec.of_team(1 - team).filter_map(|e| spans[e as usize - 1].iter().find(|s| s.0 <= t && t < s.1).map(|s| (e, s.1))).collect();
                if dead.is_empty() || !rec.hero(p, t).alive || !rec.beyond(team, rec.hero(p, t).at) { t += SECOND; continue }
                // until it leaves that half or dies
                let mut end = t;
                while end < rec.end() && rec.hero(p, end).alive && rec.beyond(team, rec.hero(p, end).at) { end += SECOND / 4 }
                let back = |at: Tick| dead.iter().map(|(e, alive)| alive + (far(bases[1 - team as usize], rec.hero(p, at).at) / rides[*e as usize - 1] * SECOND as f32) as Tick).min().unwrap_or(Tick::MAX);
                let point = (t..end).step_by(SECOND as usize / 4).find(|at| *at >= back(*at));
                // the push that ended the match was right
                if let Some(point) = point.filter(|_| end < rec.end() || rec.source.game.winner != Some(team)) {
                    // a side with more alive may stay and take what is there
                    let living = |t: u8, at: Tick| rec.of_team(t).filter(|p| rec.hero(*p, at).alive).count();
                    let more = (point..end).filter(|at| living(1 - team, *at) >= living(team, *at)).count() as f64 / SECOND as f64;
                    over[p as usize - 1] += more;
                    let died = end < rec.end() && !rec.hero(p, end).alive;
                    if died && more >= 2.0 { out.moments.push(Moment { id: "overstay".into(), module: M, at: point, until: end, team: team + 1, players: vec![p], place: Some(rec.hero(p, point).at), title: "Задержался и погиб".into(), detail: format!("{} остался на чужой половине ещё {more:.0} с после того, как погибшие враги могли вернуться.", c.name(p)), weight: more, values: [("seconds".to_owned(), round(more))].into() }) }
                }
                t = end.max(t + SECOND);
            }
        }
    }
    out.players(M, Outline { id: "overstay", title: "Лишние секунды после убийства", about: "Сколько секунд герой оставался на чужой половине после того, как погибшие враги уже могли вернуться: возрождение плюс дорога верхом от их базы. Секунды, когда своих живых больше, не считаются.", unit: Unit::Seconds, better: Better::Less, main: true }, |p| Some(over[p as usize - 1]));
    out.miss(M, "Дорога врага после возрождения", "Считается по прямой от базы, поэтому граница немного раньше настоящей.");
}
/// Deaths whose times touch: how long the side was not whole against the longest of them alone.
fn staggered(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let mut lost = [0.0f64; 2];
    for team in 0..2u8 {
        let mut all: Vec<(Tick, Tick, PlayerId)> = rec.of_team(team).flat_map(|p| rec.dead_spans(p).into_iter().map(move |s| (s.0, s.1, p))).collect();
        all.sort_unstable();
        let mut groups: Vec<(Tick, Tick, Tick, Vec<PlayerId>)> = Vec::new();
        for (a, b, p) in all { match groups.last_mut() { Some(g) if a <= g.1 => { g.1 = g.1.max(b); g.2 = g.2.max(b - a); g.3.push(p) } _ => groups.push((a, b, b - a, vec![p])) } }
        for (a, b, longest, who) in groups {
            let more = seconds((b - a) - longest);
            lost[team as usize] += more;
            if who.len() >= 2 && more >= 15.0 { out.moments.push(Moment { id: "staggered".into(), module: M, at: a, until: b, team: team + 1, place: None, title: "Умирали по одному".into(), detail: format!("Сторона была неполной {:.0} с; погибни они вместе, было бы {:.0} с.", seconds(b - a), seconds(longest)), players: who, weight: more, values: [("extra_seconds".to_owned(), round(more))].into() }) }
        }
    }
    out.teams(M, Outline { id: "staggered", title: "Потеряно из-за смертей по одному", about: "На сколько секунд дольше сторона была неполной, чем если бы те же герои погибли одновременно.", unit: Unit::Seconds, better: Better::Less, main: true }, |t| Some(lost[t as usize]));
}
/// The loops a side reached its levels.
fn levels(c: &Context, team: u8) -> BTreeMap<u32, Tick> {
    let mut out = BTreeMap::new();
    for s in c.rec.source.game.named("LevelUp").filter(|s| c.rec.team(s.number("PlayerID") as u8) == Some(team)) { out.entry(s.number("Level") as u32).or_insert(s.at); }
    out
}
fn tiers(c: &Context, out: &mut Report) {
    let (rec, game) = (c.rec, &c.rec.source.game);
    let all = [levels(c, 0), levels(c, 1)];
    let mut had = [[0.0f64; 2]; 2];
    for tier in [10, 13, 16, 20] {
        let at = [all[0].get(&tier).copied(), all[1].get(&tier).copied()];
        let (team, from, until) = match at { [Some(a), Some(b)] if a < b => (0u8, a, b), [Some(a), Some(b)] if b < a => (1, b, a), [Some(a), None] => (0, a, rec.end()), [None, Some(b)] => (1, b, rec.end()), _ => continue };
        let within = |t: Tick| (from..until).contains(&t);
        let towns = game.named("TownStructureDeath").filter(|s| within(s.at) && s.all("KillingPlayer").any(|p| rec.team(p as u8) == Some(team))).count();
        let camps = game.named("JungleCampCapture").filter(|s| within(s.at) && s.number("TeamID") as u8 == team + 1).count();
        let kills = rec.deaths().filter(|d| within(d.0) && rec.team(d.1) == Some(1 - team)).count();
        had[team as usize][0] += seconds(until - from);
        had[team as usize][1] += (towns + camps + kills) as f64;
        if seconds(until - from) >= 10.0 {
            out.moments.push(Moment { id: "tier".into(), module: M, at: from, until, team: team + 1, players: Vec::new(), place: None, title: format!("Уровень {tier} раньше врага"), detail: format!("{:.0} с преимущества: форты и крепости {towns}, лагеря {camps}, убийства {kills}.", seconds(until - from)), weight: seconds(until - from), values: [("seconds", seconds(until - from)), ("structures", towns as f64), ("camps", camps as f64), ("kills", kills as f64)].map(|(k, v)| (k.to_owned(), round(v))).into() });
        }
    }
    out.teams(M, Outline { id: "tier_time", title: "Время с преимуществом таланта", about: "Сколько секунд сторона имела уровень 10, 13, 16 или 20, которого у врага ещё не было.", unit: Unit::Seconds, better: Better::More, main: true }, |t| Some(had[t as usize][0]));
    out.teams(M, Outline { id: "tier_gain", title: "Взято за это время", about: "Форты, крепости, лагеря и убийства, пока преимущество держалось.", unit: Unit::Count, better: Better::More, main: false }, |t| Some(had[t as usize][1]));
}
fn resets(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut dry, mut came, mut wells) = ([0.0f64; 10], [0.0f64; 10], [0u32; 10]);
    let mut spread: [Vec<f64>; 2] = Default::default();
    for (at, _) in &c.objectives {
        for p in 1..=10u8 {
            let (h, k) = (rec.hero(p, *at), p as usize - 1);
            // of those whose resource is mana: it comes back by itself
            if h.alive && h.energy_max > 0.0 && rec.unit_kind(p).is_some_and(|u| u.energy_regen > 0.0) { came[k] += 1.0; dry[k] += (h.energy / h.energy_max < c.set.low_mana) as u8 as f64 }
            wells[k] += rec.fountains.iter().filter(|f| f.1 == p && f.0 + ticks(c.set.well_before[1]) >= *at && f.0 + ticks(c.set.well_before[0]) <= *at).count() as u32;
        }
        // back at the base by a leap over the map in the minute before
        for team in 0..2u8 {
            let base = rec.base(team);
            let back: Vec<Tick> = rec.of_team(team).filter_map(|p| (at.saturating_sub(ticks(60.0))..*at).rev().find(|t| { let (a, b) = (rec.hero(p, t.saturating_sub(1)), rec.hero(p, *t)); a.alive && b.alive && far(a.at, b.at) > 20.0 && far(b.at, base) <= 20.0 })).collect();
            if let (true, Some(a), Some(b)) = (back.len() >= 2, back.iter().min(), back.iter().max()) { spread[team as usize].push(seconds(b - a)) }
        }
    }
    out.players(M, Outline { id: "dry_objective", title: "К событию без маны", about: "На сколько событий карты герой пришёл с маной меньше 40%.", unit: Unit::Percent, better: Better::Less, main: true }, |p| percent(dry[p as usize - 1], came[p as usize - 1]));
    out.players(M, Outline { id: "well_before", title: "Колодец перед событием", about: "Сколько раз герой выпил колодец за 30–50 секунд до события карты: к событию он уже не готов.", unit: Unit::Count, better: Better::Less, main: false }, |p| Some(wells[p as usize - 1] as f64));
    out.teams(M, Outline { id: "hearth_spread", title: "Разброс возвращений на базу", about: "Между первым и последним возвращением камнем за минуту до события карты.", unit: Unit::Seconds, better: Better::Less, main: false }, |t| mean(&spread[t as usize]));
}
/// What each side got from one event of the map to the next: in experience, the game's own measure of what a thing is worth at that minute.
fn trades(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let gain = |team: u8, a: Tick, b: Tick| (rec.xp(team, b.min(rec.end() - 1)) - rec.xp(team, a)) as f64;
    let mut sides = [Vec::new(), Vec::new()];
    for (k, (at, _)) in c.objectives.iter().enumerate() {
        let until = c.map_events.iter().find(|e| e.0 > at + ticks(20.0)).map_or(rec.end(), |e| e.0).min(at + ticks(120.0));
        // who came: a hero that fought or stood where most of the ten were
        let mut middle = [0.0f32; 2];
        let mut n = 0.0;
        for x in c.clashes.iter().filter(|x| x.from < until && x.until > *at) { let w = x.damage.len() as f32; middle = [middle[0] + x.place[0] * w, middle[1] + x.place[1] * w]; n += w }
        if n == 0.0 { continue }
        middle = [middle[0] / n, middle[1] / n];
        let there = |team: u8| rec.of_team(team).filter(|p| (*at..until).step_by(16).any(|t| { let h = rec.hero(*p, t); h.alive && far(h.at, middle) <= 2.0 * c.set.around })).count();
        let (came, got) = ([there(0), there(1)], [gain(0, *at, until), gain(1, *at, until)]);
        for t in 0..2 { sides[t].push(got[t] - got[1 - t]) }
        for team in 0..2usize {
            if came[team] + 2 > came[1 - team] { continue }
            let better = got[team] > got[1 - team];
            out.moments.push(Moment { id: "trade".into(), module: M, at: *at, until, team: team as u8 + 1, players: Vec::new(), place: Some(middle), title: format!("Обмен на карте вместо события {}: {}", k + 1, if better { "выгодный" } else { "невыгодный" }), detail: format!("Пришли {} против {}. За это время свои получили {:.0} опыта, враг {:.0}.", came[team], came[1 - team], got[team], got[1 - team]), weight: (got[1 - team] - got[team]).abs(), values: [("own_xp".to_owned(), round(got[team])), ("enemy_xp".to_owned(), round(got[1 - team]))].into() });
        }
    }
    out.teams(M, Outline { id: "trade", title: "Обмены во время событий", about: "На сколько больше опыта, чем враг, сторона в среднем получала во время событий карты: крипы, наёмники, строения и убийства по цене этой минуты.", unit: Unit::Points, better: Better::More, main: false }, |t| mean(&sides[t as usize]));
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
