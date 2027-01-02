//! C. Fights: whom a side hit together, controls one after another, ultimates that waited, who came to help and how soon, healing that saved.
use crate::context::*;
use crate::recording::{index, HEROIC};
use crate::report::*;
use crate::telemetry::*;
use std::collections::{BTreeMap, BTreeSet};

const M: Module = Module::Fights;
/// An enemy so near has come at one, in cells: beyond any melee weapon's reach with both bodies.
const DIVE: f32 = 4.0;

pub fn tell(c: &Context, out: &mut Report) {
    focus(c, out);
    chains(c, out);
    ultimates(c, out);
    peeling(c, out);
    healing(c, out);
}
/// Of all a side dealt within every window what went into its first target.
pub fn focused(c: &Context, clash: &Clash, team: u8) -> Option<f64> {
    let (rec, window) = (c.rec, ticks(c.set.focus_window));
    let blows: Vec<(Tick, PlayerId, f64)> = clash.damage.iter().map(|k| &rec.damage[*k]).filter(|d| rec.team(d.player) == Some(team)).map(|d| (d.tick, d.victim_player, (d.amount + d.absorbed) as f64)).collect();
    let (mut a, mut b, mut by) = (0, 0, BTreeMap::<PlayerId, f64>::new());
    let (mut first, mut all) = (0.0, 0.0);
    for t in clash.from..=clash.until {
        while blows.get(b).is_some_and(|x| x.0 <= t) { *by.entry(blows[b].1).or_default() += blows[b].2; b += 1 }
        while a < b && blows[a].0 + window <= t { *by.entry(blows[a].1).or_default() -= blows[a].2; a += 1 }
        if a == b { continue }
        let sum: f64 = by.values().sum();
        if sum > 0.0 { all += sum; first += by.values().copied().fold(0.0, f64::max) }
    }
    (all > 0.0).then(|| 100.0 * first / all)
}
fn focus(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut sides, mut empty): ([Vec<(f64, f64)>; 2], [[f64; 2]; 10]) = (Default::default(), [[0.0; 2]; 10]);
    for clash in &c.clashes {
        let end = clash.until + ticks(c.set.fight_pause);
        let mut damage = [0.0f64; 2];
        let mut into = BTreeMap::<PlayerId, f64>::new();
        for d in clash.damage.iter().map(|k| &rec.damage[*k]) {
            let sum = (d.amount + d.absorbed) as f64;
            if let Some(t) = rec.team(d.player) { damage[t as usize] += sum }
            *into.entry(d.victim_player).or_default() += sum;
            if let Some(k) = index(d.player) { empty[k][1] += sum }
        }
        // healed away in full, nobody died of it, no ultimate and nothing of the third button was spent on it
        for (victim, sum) in &into {
            let healed: f64 = rec.heals.iter().filter(|h| h.target_player == *victim && (clash.from..=end).contains(&h.tick)).map(|h| h.amount as f64).sum();
            let spent = rec.uses.iter().any(|u| u.player == *victim && (clash.from..=end).contains(&u.at) && matches!(rec.ability(u).slot.as_str(), HEROIC | "Ability3"));
            if healed < *sum || spent || clash.deaths.iter().any(|d| d.1 == *victim) { continue }
            for d in clash.damage.iter().map(|k| &rec.damage[*k]).filter(|d| d.victim_player == *victim) { if let Some(k) = index(d.player) { empty[k][0] += (d.amount + d.absorbed) as f64 } }
        }
        let focus = [focused(c, clash, 0), focused(c, clash, 1)];
        let large = clash.large(rec);
        if large { for t in 0..2 { if let Some(f) = focus[t] { sides[t].push((f, damage[t])) } } }
        let deaths = [0u8, 1].map(|t| clash.deaths.iter().filter(|d| rec.team(d.1) == Some(t)).count() as u32);
        out.fights.push(Fight { from: clash.from, until: clash.until, place: clash.place, players: clash.players.iter().copied().collect(), deaths, damage: damage.map(round), focus: focus.map(|f| f.map(round)), large,
            winner: match deaths[0].cmp(&deaths[1]) { std::cmp::Ordering::Less => 1, std::cmp::Ordering::Greater => 2, _ => 0 } });
    }
    let weighed = |v: &[(f64, f64)]| { let all: f64 = v.iter().map(|x| x.1).sum(); (all > 0.0).then(|| v.iter().map(|x| x.0 * x.1).sum::<f64>() / all) };
    out.teams(M, Outline { id: "focus", title: "Фокус по одной цели", about: "В больших боях: какая доля урона стороны за любые 2 секунды шла в одну цель.", unit: Unit::Percent, better: Better::More, main: true }, |t| weighed(&sides[t as usize]));
    out.players(M, Outline { id: "empty_damage", title: "Пустой урон", about: "Доля урона героям в боях, который полностью залечили: цель выжила и не потратила ни героическую способность, ни третью.", unit: Unit::Percent, better: Better::Less, main: false }, |p| percent(empty[p as usize - 1][0], empty[p as usize - 1][1]));
}
fn chains(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut dealt, mut wasted, mut gaps) = ([0.0f64; 10], [0.0f64; 10], [Vec::<f64>::new(), Vec::new()]);
    for target in 1..=10u8 {
        let mut all: Vec<_> = rec.control.iter().filter(|e| e.target == target && e.end > e.start && index(e.source).is_some()).collect();
        all.sort_by_key(|e| (e.start, e.end));
        for (k, a) in all.iter().enumerate() {
            dealt[a.source as usize - 1] += seconds(a.end - a.start);
            // who came later laid his over what already held
            for b in all[k + 1..].iter().take_while(|b| b.start < a.end).filter(|b| b.source != a.source) { wasted[b.source as usize - 1] += seconds(a.end.min(b.end) - b.start) }
        }
        let mut until: Option<Tick> = None;
        for e in &all {
            if let Some(u) = until.filter(|u| e.start > *u) {
                let gap = seconds(e.start - u);
                if (c.set.chain_gap[0] as f64..=c.set.chain_gap[1] as f64).contains(&gap) { if let Some(t) = rec.team(e.source) { gaps[t as usize].push(gap * 1000.0) } }
            }
            until = Some(until.map_or(e.end, |u| u.max(e.end)));
        }
    }
    out.players(M, Outline { id: "control", title: "Контроль врагов", about: "Сколько секунд враги провели в оглушении, корнях, немоте, сне и тому подобном от этого героя.", unit: Unit::Seconds, better: Better::More, main: false }, |p| Some(dealt[p as usize - 1]));
    out.players(M, Outline { id: "control_overlap", title: "Контроль внахлёст", about: "Доля секунд контроля, наложенных поверх уже действующего контроля союзника.", unit: Unit::Percent, better: Better::Less, main: true }, |p| percent(wasted[p as usize - 1], dealt[p as usize - 1]));
    out.teams(M, Outline { id: "control_gap", title: "Разрыв в цепочке контроля", about: "Обычная пауза от 0,1 до 1 секунды между двумя контролями по одной цели: столько времени у неё было на ответ.", unit: Unit::Milliseconds, better: Better::Less, main: false }, |t| median(&gaps[t as usize]));
}
fn ultimates(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut waited, mut late, mut used) = ([None::<[f64; 2]>; 10], [0u32; 10], [0u32; 10]);
    for p in 1..=10u8 {
        let Some((since, ability)) = rec.heroic(p) else { continue };
        let k = p as usize - 1;
        let sum = waited[k].insert([0.0; 2]);
        for clash in c.clashes.iter().filter(|x| x.large(rec) && x.players.contains(&p) && x.until >= since) {
            for t in clash.from.max(since)..=clash.until { if rec.hero(p, t).alive { sum[1] += 1.0; sum[0] += rec.heroic_ready(p, ability, t) as u8 as f64 } }
        }
        for u in rec.uses.iter().filter(|u| u.player == p && rec.ability(u).slot == HEROIC && u.at >= since) {
            used[k] += 1;
            let Some(clash) = c.in_clash(p, u.at) else { continue };
            // the fight was won and nobody died after it
            let team = rec.team(p).unwrap_or(0);
            let fell = |t: u8, before: bool| clash.deaths.iter().filter(|d| rec.team(d.1) == Some(t) && (d.0 < u.at) == before).count();
            if fell(1 - team, true) > fell(team, true) + 1 && fell(0, false) + fell(1, false) == 0 {
                late[k] += 1;
                out.moments.push(Moment { id: "late_ultimate".into(), module: M, at: u.at, until: u.at, team: team + 1, players: vec![p], place: Some(rec.hero(p, u.at).at), title: "Героическая после решённого боя".into(), detail: format!("{} применил её, когда бой был уже выигран: врагов погибло {}, своих {}, и после никто не погиб.", c.name(p), fell(1 - team, true), fell(team, true)), weight: 1.0, values: BTreeMap::new() });
            }
        }
    }
    out.players(M, Outline { id: "ultimate_waited", title: "Готовая героическая ждала", about: "Доля времени больших боёв, когда героическая способность была готова, но не применялась.", unit: Unit::Percent, better: Better::Less, main: true }, |p| waited[p as usize - 1].and_then(|w| percent(w[0], w[1])));
    out.players(M, Outline { id: "ultimates", title: "Применено героических", about: "Сколько раз героическая способность пошла на восстановление.", unit: Unit::Count, better: Better::Neither, main: false }, |p| Some(used[p as usize - 1] as f64));
    out.players(M, Outline { id: "ultimates_late", title: "Из них впустую", about: "Применены в уже выигранном бою, после чего никто не погиб.", unit: Unit::Count, better: Better::Less, main: false }, |p| Some(late[p as usize - 1] as f64));
}
fn peeling(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut apart, mut answers, mut asked): ([Vec<f64>; 10], [Vec<f64>; 10], [u32; 2]) = (Default::default(), Default::default(), [0; 2]);
    let carries = |team: u8| rec.of_team(team).filter(|p| rec.role(*p) == "RangedAssassin").collect::<Vec<_>>();
    for clash in c.clashes.iter().filter(|x| x.large(rec)) {
        for team in 0..2u8 {
            let carries = carries(team);
            for p in rec.of_team(team).filter(|p| matches!(rec.role(*p), "Tank" | "Healer") && rec.hero(*p, clash.from).alive) {
                let near = carries.iter().filter(|q| **q != p && rec.hero(**q, clash.from).alive).map(|q| far(rec.hero(*q, clash.from).at, rec.hero(p, clash.from).at)).fold(f32::MAX, f32::min);
                if near < 40.0 { apart[p as usize - 1].push(near as f64) } // farther: it is not in this fight
            }
            // the first blow at a carry or healer from an enemy who has come to it, and the first help: a control on the enemy, a heal on the one
            for victim in rec.of_team(team).filter(|p| matches!(rec.role(*p), "RangedAssassin" | "Healer")) {
                let Some(d) = clash.damage.iter().map(|k| &rec.damage[*k]).find(|d| d.victim_player == victim && index(d.player).is_some() && far(rec.hero(d.player, d.tick).at, d.place) <= DIVE) else { continue };
                asked[team as usize] += 1;
                let until = d.tick + ticks(5.0);
                let held = rec.control.iter().filter(|e| e.target == d.player && e.source != victim && index(e.source).is_some() && (d.tick..=until).contains(&e.start)).map(|e| (e.start, e.source));
                let healed = rec.heals.iter().filter(|h| h.target_player == victim && h.player != victim && index(h.player).is_some() && h.amount > 0.0 && (d.tick..=until).contains(&h.tick)).map(|h| (h.tick, h.player));
                if let Some((t, who)) = held.chain(healed).min() { answers[who as usize - 1].push(seconds(t - d.tick) * 1000.0) }
            }
        }
    }
    out.players(M, Outline { id: "peel_distance", title: "До стрелка в начале боя", about: "Обычное расстояние от танка или лекаря до ближайшего своего стрелка, когда начинался большой бой.", unit: Unit::Cells, better: Better::Neither, main: false }, |p| median(&apart[p as usize - 1]));
    out.players(M, Outline { id: "peel_reaction", title: "Помощь своим", about: "За сколько герой помог стрелку или лекарю, на которого прыгнул враг: контролем врага или лечением. Обычное (медианное) время.", unit: Unit::Milliseconds, better: Better::Less, main: true }, |p| median(&answers[p as usize - 1]));
    out.teams(M, Outline { id: "dives", title: "Прыжков на стрелков и лекаря", about: "Сколько раз враг подошёл вплотную и ударил первым.", unit: Unit::Count, better: Better::Less, main: false }, |t| Some(asked[t as usize] as f64));
}
fn healing(c: &Context, out: &mut Report) {
    let (rec, window) = (c.rec, ticks(c.set.clutch_window));
    let (mut all, mut over, mut clutch, mut after, mut saved) = ([0.0f64; 10], [0.0f64; 10], [0.0f64; 10], [0.0f64; 10], [const { BTreeSet::new() }; 10]);
    for h in &rec.heals {
        let (Some(k), Some(target)) = (index(h.player), index(h.target_player)) else { continue };
        if !h.hero || !rec.own_heal(h.player, h.effect) { continue }
        let amount = h.amount as f64;
        all[k] += amount;
        over[k] += h.attempted.map_or(0.0, |a| (a - h.amount).max(0.0) as f64);
        if !c.fighting(h.target_player, h.tick) { after[k] += amount }
        // without it the life would have run out within the window; and with it the hero lived through it
        let ahead: Vec<_> = (h.tick..=(h.tick + window).min(rec.end() - 1)).map(|t| &rec.at(t)[target]).collect();
        if amount > 0.0 && ahead.iter().all(|s| s.alive) && ahead.iter().any(|s| s.life + s.shield <= h.amount) { clutch[k] += amount; saved[k].insert((h.target_player, h.tick / window)); }
    }
    let healer = |p: u8| all[p as usize - 1] >= 1000.0;
    out.players(M, Outline { id: "healing", title: "Лечение героев", about: "Сколько здоровья герой своими способностями вернул себе и другим героям. Сферы, колодец, возвращение на базу и щиты не считаются.", unit: Unit::Points, better: Better::Neither, main: false }, |p| Some(all[p as usize - 1]));
    out.players(M, Outline { id: "overheal", title: "Лишнее лечение", about: "Доля лечения, ушедшая в уже полную полоску здоровья.", unit: Unit::Percent, better: Better::Less, main: false }, |p| healer(p).then(|| percent(over[p as usize - 1], all[p as usize - 1] + over[p as usize - 1])).flatten());
    out.players(M, Outline { id: "healing_calm", title: "Лечение вне боя", about: "Доля лечения целей, которые в эту секунду не дрались с героями.", unit: Unit::Percent, better: Better::Neither, main: false }, |p| healer(p).then(|| percent(after[p as usize - 1], all[p as usize - 1])).flatten());
    out.players(M, Outline { id: "clutch_healing", title: "Спасающее лечение", about: "Доля лечения, без которого цель умерла бы в следующие 2 секунды.", unit: Unit::Percent, better: Better::More, main: true }, |p| healer(p).then(|| percent(clutch[p as usize - 1], all[p as usize - 1])).flatten());
    out.players(M, Outline { id: "saves", title: "Спасений лечением", about: "Сколько раз лечение не дало союзнику или себе умереть (один раз на двухсекундный отрезок).", unit: Unit::Count, better: Better::More, main: false }, |p| Some(saved[p as usize - 1].len() as f64));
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
