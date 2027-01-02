//! G. The player behind the hero: orders that mean something, how soon it answers, where it looks, which way it steps aside, what its
//! talents gave.
use crate::context::*;
use crate::d_mechanics::{Dodge, Shot};
use crate::recording::index;
use crate::report::*;
use crate::source::Input;
use crate::telemetry::*;
use std::collections::BTreeMap;

const M: Module = Module::Mind;

pub fn tell(c: &Context, out: &mut Report, shots: &[Shot], dodges: &[Dodge]) {
    let rec = c.rec;
    let minutes = seconds(rec.end().saturating_sub(rec.gates())) / 60.0;
    let orders: Vec<Vec<Tick>> = (1..=10u8).map(|p| orders(c, p)).collect();
    out.players(M, Outline { id: "eapm", title: "Осмысленных приказов в минуту", about: "Приказы без повторных щелчков: тот же приказ не дальше клетки и не позже полсекунды после прошлого не считается.", unit: Unit::PerMinute, better: Better::Neither, main: true }, |p| (minutes > 0.0).then(|| orders[p as usize - 1].iter().filter(|t| **t >= rec.gates()).count() as f64 / minutes));

    let late = rec.gates() + ticks(c.set.late_minute * 60.0);
    let accuracy = |p: u8, after: bool| { let s: Vec<_> = shots.iter().filter(|s| s.player == p && (s.at >= late) == after).collect(); (s.len() >= 5).then(|| percent(s.iter().filter(|s| s.hit).count() as f64, s.len() as f64)).flatten() };
    if rec.end() > late + ticks(60.0) {
        out.players(M, Outline { id: "late_accuracy", title: "Точность после 18-й минуты", about: "На сколько процентных пунктов точность способностей после 18-й минуты отличается от прежней.", unit: Unit::Percent, better: Better::More, main: false }, |p| Some(accuracy(p, true)? - accuracy(p, false)?));
        out.players(M, Outline { id: "late_eapm", title: "Темп приказов после 18-й минуты", about: "На сколько процентов изменилось число осмысленных приказов в минуту.", unit: Unit::Percent, better: Better::Neither, main: false }, |p| {
            let o = &orders[p as usize - 1];
            let per = |a: Tick, b: Tick| o.iter().filter(|t| (a..b).contains(*t)).count() as f64 / seconds(b - a);
            let (before, after) = (per(rec.gates(), late), per(late, rec.end()));
            (before > 0.0).then(|| 100.0 * (after / before - 1.0))
        });
    } else { out.miss(M, "Усталость", "Матч закончился раньше 19-й минуты: сравнивать начало с концом нечем."); }

    // an enemy comes into sight near the hero after a second and more in the dark
    let mut answers: [Vec<f64>; 10] = Default::default();
    for e in 1..=10u8 {
        let mut dark = 0;
        for t in rec.gates()..rec.end() {
            let v = rec.hero(e, t);
            if !v.alive || !v.seen { dark += 1; continue }
            if dark >= SECOND { for p in (1..=10u8).filter(|p| rec.team(*p) != rec.team(e)) {
                let h = rec.hero(p, t);
                if !h.alive || far(h.at, v.at) > c.sight(p) { continue }
                if let Some(next) = c.answer(p, t, t + ticks(c.set.answer[1]), Some(e)) { answers[p as usize - 1].push(seconds(next.0 - t) * 1000.0) }
            } }
            dark = 0;
        }
    }
    out.players(M, Outline { id: "reaction", title: "Реакция на появление врага", about: "Обычное (медианное) время от появления вражеского героя рядом до приказа, который на это отвечает: ударить его или сменить направление хода. Приказы раньше 0,1 с не считаются.", unit: Unit::Milliseconds, better: Better::Less, main: true }, |p| (answers[p as usize - 1].len() >= 5).then(|| median(&answers[p as usize - 1])).flatten());

    let cameras: Vec<Vec<(Tick, [f32; 2])>> = (1..=10u8).map(|p| rec.commands.iter().filter(|x| x.1 == p).filter_map(|x| match x.2 { Input::Camera(at) => Some((x.0, at)), _ => None }).collect()).collect();
    let mut camera = [(0.0f64, 0.0f64, 0.0f64); 10]; // seconds away, all, glances
    for p in 1..=10u8 {
        let (all, k) = (&cameras[p as usize - 1], p as usize - 1);
        if all.len() < 50 { continue }
        let mut was = false;
        for t in (rec.gates()..rec.end()).step_by(4) {
            let i = all.partition_point(|x| x.0 <= t);
            let h = rec.hero(p, t);
            if i == 0 || !h.alive { continue }
            let away = far(all[i - 1].1, h.at) > c.sight(p);
            camera[k].1 += 0.25;
            camera[k].0 += if away { 0.25 } else { 0.0 };
            camera[k].2 += (away && !was) as u8 as f64;
            was = away;
        }
    }
    out.players(M, Outline { id: "tunnel", title: "Камера только на герое", about: "Доля времени живого героя, когда камера не уходила от него дальше его обзора.", unit: Unit::Percent, better: Better::Neither, main: false }, |p| { let x = camera[p as usize - 1]; percent(x.1 - x.0, x.1) });
    out.players(M, Outline { id: "glances", title: "Взглядов на карту в минуту", about: "Сколько раз в минуту камера уходила дальше обзора своего героя.", unit: Unit::PerMinute, better: Better::More, main: true }, |p| { let x = camera[p as usize - 1]; (x.1 > 0.0).then(|| x.2 / (x.1 / 60.0)) });

    let turns = |p: u8| dodges.iter().filter(|d| d.player == p).filter_map(|d| d.turn).collect::<Vec<f64>>();
    out.players(M, Outline { id: "dodge_left", title: "Уходит влево от снаряда", about: "Из уклонений в сторону: доля шагов влево, если смотреть вдоль полёта снаряда. Около 50% — предугадать нельзя.", unit: Unit::Percent, better: Better::Neither, main: false }, |p| { let t: Vec<f64> = turns(p).into_iter().filter(|a| (20.0..=160.0).contains(&a.abs())).collect(); (t.len() >= 5).then(|| percent(t.iter().filter(|a| **a > 0.0).count() as f64, t.len() as f64)).flatten() });
    out.players(M, Outline { id: "dodge_angle", title: "Угол уклонения", about: "Обычный (медианный) угол между полётом снаряда и тем, куда пошёл герой.", unit: Unit::Degrees, better: Better::Neither, main: false }, |p| { let t: Vec<f64> = turns(p).iter().map(|a| a.abs()).collect(); (t.len() >= 5).then(|| median(&t)).flatten() });
    tells(c, out, &orders, &cameras);

    let mut gave = BTreeMap::<(u8, String), [f64; 2]>::new();
    for t in &rec.talents { let g = gave.entry((t.player, t.talent.clone())).or_default(); g[0] += t.damage as f64; g[1] += t.heal as f64 }
    out.talents = gave.into_iter().map(|((player, talent), g)| Talent { player, talent, damage: round(g[0]), heal: round(g[1]) }).collect();
    out.miss(M, "Полная ценность таланта", "Учтены урон и лечение эффектов, которые без таланта не срабатывают. Талант, который усиливает уже имеющийся эффект, заблокированный им урон, мана и секунды контроля движком по талантам не разделяются.");
}
/// Orders without the clicks that only repeat the last one.
fn orders(c: &Context, p: PlayerId) -> Vec<Tick> {
    let mut last: Option<(Tick, Option<(u16, u8)>, Option<[f32; 2]>, Option<u32>)> = None;
    c.rec.commands.iter().filter(|x| x.1 == p).filter_map(|x| {
        let Input::Order { ability, point, unit } = &x.2 else { return None };
        let same = last.as_ref().is_some_and(|l| l.1 == *ability && l.3 == *unit && x.0 <= l.0 + ticks(c.set.click_window) && match (l.2, point) { (Some(a), Some(b)) => far(a, *b) <= c.set.click_apart, (None, None) => true, _ => false });
        last = Some((x.0, *ability, *point, *unit));
        (!same).then_some(x.0)
    }).collect()
}
/// What a player does otherwise two to four seconds before it falls on an enemy from the dark: against its own usual, in deviations.
fn tells(c: &Context, out: &mut Report, orders: &[Vec<Tick>], cameras: &[Vec<(Tick, [f32; 2])>]) {
    let rec = c.rec;
    let measure = |p: u8, at: Tick| -> Option<[f64; 2]> {
        let (a, b) = (at.checked_sub(4 * SECOND)?, at.checked_sub(2 * SECOND)?);
        let o = &orders[p as usize - 1];
        let clicks = (o.partition_point(|t| *t < b) - o.partition_point(|t| *t < a)) as f64;
        let cam = &cameras[p as usize - 1];
        let i = cam.partition_point(|x| x.0 <= b);
        let away = if i == 0 { return None } else { far(cam[i - 1].1, rec.hero(p, b).at) as f64 };
        Some([clicks, away])
    };
    let mut told = [[None::<f64>; 2]; 10];
    for p in 1..=10u8 {
        let team = rec.team(p).unwrap_or(0);
        let ganks: Vec<Tick> = c.clashes.iter().filter(|x| x.players.contains(&p)).filter_map(|x| {
            let first = x.damage.iter().map(|k| &rec.damage[*k]).find(|d| rec.team(d.player) == Some(team))?;
            (first.player == p && (first.tick.saturating_sub(4 * SECOND)..first.tick.saturating_sub(SECOND)).all(|t| !rec.hero(p, t).seen)).then_some(first.tick)
        }).collect();
        if ganks.len() < 3 { continue }
        let usual: Vec<[f64; 2]> = (rec.gates()..rec.end()).step_by(2 * SECOND as usize).filter(|t| rec.hero(p, *t).alive).filter_map(|t| measure(p, t)).collect();
        let before: Vec<[f64; 2]> = ganks.iter().filter_map(|t| measure(p, *t)).collect();
        for k in 0..2 {
            let all: Vec<f64> = usual.iter().map(|u| u[k]).collect();
            let (Some(m), Some(b)) = (mean(&all), mean(&before.iter().map(|u| u[k]).collect::<Vec<_>>())) else { continue };
            let deviation = (all.iter().map(|v| (v - m).powi(2)).sum::<f64>() / all.len() as f64).sqrt();
            // of a mean of so many
            if deviation > 0.0 { told[p as usize - 1][k] = Some((b - m) / (deviation / (before.len() as f64).sqrt())) }
        }
    }
    out.players(M, Outline { id: "tell_clicks", title: "Выдаёт себя щелчками", about: "Насколько темп приказов за 2–4 секунды до нападения из темноты отличается от обычного, в стандартных отклонениях. Больше 2 или меньше −2 — заметная привычка.", unit: Unit::Count, better: Better::Neither, main: false }, |p| told[p as usize - 1][0]);
    out.players(M, Outline { id: "tell_camera", title: "Выдаёт себя камерой", about: "То же для расстояния камеры от героя.", unit: Unit::Count, better: Better::Neither, main: false }, |p| told[p as usize - 1][1]);
    let _ = index;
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
