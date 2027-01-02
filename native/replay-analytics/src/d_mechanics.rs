//! D. Hands: basic attacks against what the weapon allows, abilities that hit, sidesteps out of missiles, bodies in the way.
use crate::context::*;
use crate::recording::{index, Use, HEROIC};
use crate::report::*;
use crate::source::{order_point, Input};
use crate::telemetry::*;
use std::collections::{BTreeMap, BTreeSet};

const M: Module = Module::Mechanics;

/// An enemy's missile that would have met the hero had it stood still.
#[derive(Clone, Copy, Debug)]
pub struct Dodge { pub at: Tick, pub player: PlayerId, pub from: PlayerId, /// milliseconds to its next order
    pub reaction: Option<f64>, /// degrees from the missile's way to the way it went; to the left above 0
    pub turn: Option<f64>, pub hit: bool }
/// An ability aimed at a point with enemies near enough.
pub struct Shot { pub at: Tick, pub player: PlayerId, pub hit: bool, /// seconds the missile needed to the nearest enemy
    pub flight: Option<f64> }

pub fn tell(c: &Context, out: &mut Report, shots: &[Shot], dodges: &[Dodge]) {
    attacks(c, out);
    let of = |p: u8| shots.iter().filter(move |s| s.player == p);
    out.players(M, Outline { id: "accuracy", title: "Точность способностей", about: "Доля способностей в точку, попавших хотя бы в одного вражеского героя, когда враг был в досягаемости.", unit: Unit::Percent, better: Better::More, main: true }, |p| (of(p).count() >= 5).then(|| percent(of(p).filter(|s| s.hit).count() as f64, of(p).count() as f64)).flatten());
    out.players(M, Outline { id: "accuracy_hard", title: "Точность с поправкой на полёт", about: "То же по способностям со снарядом; попадание весит столько, сколько секунд снаряду было лететь до врага.", unit: Unit::Percent, better: Better::More, main: false }, |p| {
        let all: Vec<(f64, bool)> = of(p).filter_map(|s| Some((s.flight?, s.hit))).collect();
        (all.len() >= 5).then(|| percent(all.iter().filter(|s| s.1).map(|s| s.0).sum(), all.iter().map(|s| s.0).sum())).flatten()
    });
    out.players(M, Outline { id: "shots", title: "Способностей в точку", about: "Сколько раз герой целился способностью при враге в досягаемости.", unit: Unit::Count, better: Better::Neither, main: false }, |p| Some(of(p).count() as f64));
    let at = |p: u8| dodges.iter().filter(move |d| d.player == p);
    out.players(M, Outline { id: "dodged", title: "Увернулся от снарядов", about: "Доля вражеских снарядов способностей, летевших прямо в героя, которые не попали.", unit: Unit::Percent, better: Better::More, main: true }, |p| (at(p).count() >= 5).then(|| percent(at(p).filter(|d| !d.hit).count() as f64, at(p).count() as f64)).flatten());
    out.players(M, Outline { id: "dodge_reaction", title: "Реакция на снаряд", about: "По снарядам, от которых герой ушёл: обычное (медианное) время от появления снаряда до первого приказа, сменившего направление хода. Приказы раньше 0,1 с не считаются: они были отданы до снаряда.", unit: Unit::Milliseconds, better: Better::Less, main: false }, |p| { let r: Vec<f64> = at(p).filter(|d| !d.hit).filter_map(|d| d.reaction).collect(); (r.len() >= 5).then(|| median(&r)).flatten() });
    blocking(c, out);
    out.miss(M, "Случайно отменённые атаки", "Движок не сообщает начало замаха, только сам выстрел или удар, поэтому отмену замаха не отличить от ожидания.");
}
fn attacks(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut could, mut did, mut moving, mut pairs) = ([0.0f64; 10], [0.0f64; 10], [0u32; 10], [0u32; 10]);
    let in_reach = |p: PlayerId, t: Tick| {
        let (h, body) = (rec.hero(p, t), rec.unit_kind(p).map_or(0.0, |k| k.radius));
        h.alive && h.arms.period > 0.0 && (1..=10u8).any(|e| { let v = rec.hero(e, t); rec.team(e) != rec.team(p) && v.alive && rec.sees_hero(e, t) && far(v.at, h.at) - body - rec.unit_kind(e).map_or(0.0, |k| k.radius) <= h.arms.range })
    };
    for p in 1..=10u8 {
        let k = p as usize - 1;
        for t in rec.gates()..rec.end() { if in_reach(p, t) { could[k] += 1.0 / (SECOND as f64 * rec.hero(p, t).arms.period as f64) } }
        let own: Vec<Tick> = rec.attacks.iter().filter(|a| a.1 == p && a.0 >= rec.gates()).map(|a| a.0).collect();
        did[k] = own.iter().filter(|t| in_reach(p, **t)).count() as f64;
        for w in own.windows(2).filter(|w| in_reach(p, w[0]) && (w[1] - w[0]) as f32 <= rec.hero(p, w[0]).arms.period * 1.5 * SECOND as f32) {
            pairs[k] += 1;
            moving[k] += (w[0]..w[1]).any(|t| rec.hero(p, t).v != [0.0; 2]) as u32;
        }
    }
    out.players(M, Outline { id: "attack_uptime", title: "Автоатаки от возможных", about: "Сколько автоатак сделано, пока вражеский герой был в дальности оружия, от числа, которое позволяла скорость атаки.", unit: Unit::Percent, better: Better::More, main: true }, |p| (could[p as usize - 1] >= 10.0).then(|| percent(did[p as usize - 1], could[p as usize - 1]).map(|v| v.min(100.0))).flatten());
    out.players(M, Outline { id: "attack_move", title: "Движение между атаками", about: "Доля пар автоатак подряд, между которыми герой успел пройти.", unit: Unit::Percent, better: Better::More, main: false }, |p| (pairs[p as usize - 1] >= 10).then(|| percent(moving[p as usize - 1] as f64, pairs[p as usize - 1] as f64)).flatten());
}
/// The uses of abilities that were ordered to a point.
fn aimed<'a>(c: &'a Context) -> impl Iterator<Item = (&'a Use, [f32; 2])> + 'a {
    let rec = c.rec;
    rec.uses.iter().filter(move |u| matches!(rec.ability(u).slot.as_str(), "Ability1" | "Ability2" | "Ability3" | HEROIC | "Trait")).filter_map(move |u| {
        let from = rec.commands.partition_point(|x| x.0 + 2 * SECOND < u.at);
        rec.commands[from..].iter().take_while(|x| x.0 <= u.at).filter(|x| x.1 == u.player).filter_map(|x| match &x.2 {
            Input::Order { ability: Some((link, _)), point: Some(point), unit: None } if rec.abilities.get(*link as usize).is_some_and(|a| *a == rec.ability(u).ability) => Some(*point),
            _ => None,
        }).last().map(|point| (u, point))
    })
}
pub fn shots(c: &Context) -> Vec<Shot> {
    let rec = c.rec;
    // of the ability's own damage, to whomever, the most comes soon after it was used: else it is a mine, a charge or a creature, not a shot
    let mut soon = BTreeMap::<(PlayerId, usize), bool>::new();
    for (u, _) in aimed(c) { soon.entry((u.player, u.ability)).or_insert_with(|| {
        let ability = rec.ability(u);
        let own: BTreeSet<u32> = rec.effects.iter().enumerate().filter(|e| ability.effects.contains_key(e.1)).map(|e| e.0 as u32).collect();
        let used: Vec<Tick> = rec.uses.iter().filter(|x| (x.player, x.ability) == (u.player, u.ability)).map(|x| x.at).collect();
        let (mut all, mut near) = (0, 0);
        for d in rec.damage.iter().filter(|d| d.player == u.player && own.contains(&d.effect)) { all += 1; let k = used.partition_point(|t| *t <= d.tick); near += (k > 0 && d.tick - used[k - 1] <= ticks(3.0)) as u32 }
        2 * near > all
    }); }
    aimed(c).filter(|(u, _)| soon[&(u.player, u.ability)]).filter_map(|(u, _)| {
        let ability = rec.ability(u);
        let (me, reach) = (rec.hero(u.player, u.at).at, if ability.range < 100.0 { ability.range + ability.radius } else { c.sight(u.player) });
        let near = (1..=10u8).filter(|e| rec.team(*e) != rec.team(u.player) && rec.hero(*e, u.at).alive).map(|e| far(rec.hero(e, u.at).at, me)).fold(f32::MAX, f32::min);
        if near > reach { return None }
        let hit = rec.damage[rec.damage.partition_point(|d| d.tick < u.at)..].iter().take_while(|d| d.tick <= u.at + ticks(3.0))
            .any(|d| d.player == u.player && d.hero && rec.team(d.victim_player) != rec.team(u.player) && rec.effects.get(d.effect as usize).is_some_and(|e| ability.effects.contains_key(e)));
        let flight = missile_of(c, u).map(|m| (near / speed(m)) as f64);
        Some(Shot { at: u.at, player: u.player, hit, flight })
    }).collect()
}
fn speed(m: &crate::recording::Missile) -> f32 { (m.first_v[0].powi(2) + m.first_v[1].powi(2)).sqrt().max(0.1) }
fn missile_of<'a>(c: &'a Context, u: &Use) -> Option<&'a crate::recording::Missile> {
    let from = c.rec.missiles.partition_point(|m| m.born < u.at);
    c.rec.missiles[from..].iter().take_while(|m| m.born <= u.at + SECOND / 2).find(|m| m.player == u.player && speed(m) > 1.0)
}
pub fn dodges(c: &Context) -> Vec<Dodge> {
    let rec = c.rec;
    // the kinds of missiles that follow an ability aimed at a point, and never a basic attack
    let mut kinds: BTreeSet<u32> = aimed(c).filter_map(|(u, _)| missile_of(c, u).map(|m| m.kind)).collect();
    for m in &rec.missiles { let k = rec.attacks.partition_point(|a| a.0 + 1 < m.born); if rec.attacks[k..].iter().take_while(|a| a.0 <= m.born).any(|a| a.1 == m.player) && !aimed_near(c, m) { kinds.remove(&m.kind); } }
    let mut out = Vec::new();
    for m in rec.missiles.iter().filter(|m| index(m.player).is_some() && kinds.contains(&m.kind)) {
        let v = speed(m);
        let way = [m.first_v[0] / v, m.first_v[1] / v];
        for p in 1..=10u8 {
            let h = rec.hero(p, m.born);
            if rec.team(p) == rec.team(m.player) || !h.alive { continue }
            let to = [h.at[0] - m.from[0], h.at[1] - m.from[1]];
            let along = to[0] * way[0] + to[1] * way[1];
            let aside = (to[0] * way[1] - to[1] * way[0]).abs();
            let body = rec.unit_kind(p).map_or(0.0, |k| k.radius);
            // it flies through the body, and far enough
            if along <= 0.0 || aside > body || along > far(m.from, m.to) + 2.0 * body { continue }
            let meets = m.born + (along / v * SECOND as f32) as Tick;
            if meets < m.born + 2 { continue }
            let next = c.answer(p, m.born, meets, None);
            let turn = next.map(|x| x.1).map(|t| ((way[0] * t[1] - way[1] * t[0]).atan2(way[0] * t[0] + way[1] * t[1]) as f64).to_degrees());
            let k = rec.damage.partition_point(|d| d.tick + 2 < meets);
            let hit = rec.damage[k..].iter().take_while(|d| d.tick <= meets + SECOND / 2).any(|d| d.player == m.player && d.hero && d.victim_player == p);
            out.push(Dodge { at: m.born, player: p, from: m.player, reaction: next.map(|x| seconds(x.0 - m.born) * 1000.0), turn, hit });
        }
    }
    out
}
fn aimed_near(c: &Context, m: &crate::recording::Missile) -> bool { c.rec.uses.iter().any(|u| u.player == m.player && u.at <= m.born && m.born <= u.at + SECOND / 2) }

/// A fleeing enemy that rubs along a hero: how much of its way the body took.
fn blocking(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut blocked, mut time) = ([0.0f64; 10], BTreeMap::<(PlayerId, PlayerId), (Tick, Tick, [f32; 2], f32)>::new());
    let mut finish = |me: PlayerId, enemy: PlayerId, s: (Tick, Tick, [f32; 2], f32)| {
        if s.1 - s.0 < 4 { return }
        let went = far(rec.hero(enemy, s.1).at, s.2);
        if s.3 > went { blocked[me as usize - 1] += (s.3 - went) as f64 / rec.hero(enemy, s.0).arms.speed.max(1.0) as f64 }
    };
    for t in rec.gates()..rec.end() {
        for me in 1..=10u8 {
            let h = rec.hero(me, t);
            if !h.alive { continue }
            for enemy in (1..=10u8).filter(|e| rec.team(*e) != rec.team(me)) {
                let e = rec.hero(enemy, t);
                let touch = rec.unit_kind(me).map_or(0.0, |k| k.inner) + rec.unit_kind(enemy).map_or(0.0, |k| k.inner) + 0.25;
                // it walks home, and the body is on its way
                let home = rec.base(rec.team(enemy).unwrap_or(0));
                let on_way = (h.at[0] - e.at[0]) * (home[0] - e.at[0]) + (h.at[1] - e.at[1]) * (home[1] - e.at[1]) > 0.0;
                let walks = order_point(&e.order).is_some_and(|o| (o[0] - e.at[0]) * (home[0] - e.at[0]) + (o[1] - e.at[1]) * (home[1] - e.at[1]) > 0.0);
                let touching = e.alive && walks && on_way && far(h.at, e.at) <= touch;
                match (touching, time.get_mut(&(me, enemy))) {
                    (true, Some(s)) => { s.1 = t; s.3 += e.arms.speed / SECOND as f32 }
                    (true, None) => { time.insert((me, enemy), (t, t, e.at, 0.0)); }
                    (false, Some(_)) => { let s = time.remove(&(me, enemy)).unwrap(); finish(me, enemy, s) }
                    _ => {}
                }
            }
        }
    }
    out.players(M, Outline { id: "body_block", title: "Задержал телом", about: "Сколько секунд хода домой враги потеряли, упираясь в этого героя.", unit: Unit::Seconds, better: Better::More, main: false }, |p| Some(blocked[p as usize - 1]));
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
