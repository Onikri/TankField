//! B. Who sees what: time out of the enemy's sight, deaths from walking into the dark, the sight before an event of the map.
use crate::context::*;
use crate::report::*;
use crate::telemetry::*;

const M: Module = Module::Vision;

pub fn tell(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let mut hidden = [[0u32; 2]; 10];
    let bases = [rec.base(0), rec.base(1)];
    for t in rec.gates()..rec.end() {
        for (k, h) in rec.at(t).iter().enumerate() {
            let team = rec.team(k as u8 + 1).unwrap_or(0) as usize;
            if !h.alive || far(h.at, bases[team]) <= 20.0 { continue }
            hidden[k][1] += 1;
            hidden[k][0] += !h.seen as u32;
        }
    }
    out.players(M, Outline { id: "threat_time", title: "Вне обзора врага", about: "Доля времени живого героя вне базы, когда враг не видел места, где он стоит. Чем больше, тем меньше враг знает.", unit: Unit::Percent, better: Better::More, main: true }, |p| percent(hidden[p as usize - 1][0] as f64, hidden[p as usize - 1][1] as f64));

    let mut blind = [0u32; 10];
    for (at, player, killers, place) in rec.deaths() {
        let Some(team) = rec.team(player) else { continue };
        // the first blow of the enemy's heroes in what ended with the death
        let mut first = at;
        for d in rec.damage.iter().rev().filter(|d| d.hero && d.victim_player == player && d.tick <= at && rec.team(d.player) == Some(1 - team) && d.player <= 10) { if d.tick + ticks(c.set.fight_pause) < first { break } first = d.tick }
        let missing: Vec<PlayerId> = rec.of_team(1 - team).filter(|e| { let h = rec.hero(*e, first); h.alive && !h.seen }).collect();
        // walked into it: the side did not see two seconds ago the ground the hero stands on at the first blow
        let at_first = rec.hero(player, first).at;
        if missing.len() < 2 || c.sees(team, first.saturating_sub(ticks(2.0)), at_first) { continue }
        blind[player as usize - 1] += 1;
        out.moments.push(Moment { id: "blind_death".into(), module: M, at: first, until: at, team: team + 1, players: vec![player], place: Some(place), title: "Смерть вслепую".into(), detail: format!("{} вошёл туда, где свои не видели; на карте не было врагов: {}.", c.name(player), missing.iter().map(|p| c.name(*p)).collect::<Vec<_>>().join(", ")), weight: missing.len() as f64, values: [("missing_enemies".to_owned(), missing.len() as f64), ("killers".to_owned(), killers.len() as f64)].into() });
    }
    out.players(M, Outline { id: "blind_deaths", title: "Смерти вслепую", about: "Герой вошёл туда, где его сторона две секунды назад не видела, хотя двух и более врагов не было на карте, и погиб.", unit: Unit::Count, better: Better::Less, main: true }, |p| Some(blind[p as usize - 1] as f64));

    let walkable = c.ground.iter().filter(|g| **g).count() as f64;
    let mut seen: [Vec<f64>; 2] = Default::default();
    for (n, (at, _)) in c.objectives.iter().enumerate() {
        let before: Vec<_> = rec.sight.iter().filter(|s| s.0 + ticks(c.set.vision_before) >= *at && s.0 < *at).collect();
        if before.is_empty() { continue }
        for team in 0..2usize {
            let mut squares = vec![0u32; 128 * 128];
            for (_, s) in &before { for y in 0..128 { let row = s[team][y]; if row != 0 { for x in 0..128 { squares[y * 128 + x] += (row >> x & 1) as u32 } } } }
            let sum: u32 = squares.iter().zip(&c.ground).filter(|g| *g.1).map(|g| *g.0).sum();
            if let Some(p) = percent(sum as f64, walkable * before.len() as f64) { seen[team].push(p) }
            let cells = (0..64 * 64).map(|k| { let (x, y) = (k % 64 * 2, k / 64 * 2); ([y * 128 + x, y * 128 + x + 1, (y + 1) * 128 + x, (y + 1) * 128 + x + 1].iter().map(|s| squares[*s]).max().unwrap_or(0) * 255 / before.len() as u32) as u8 }).collect();
            out.heats.push(Heat { id: format!("sight_{}_{}", n + 1, team + 1), title: format!("Обзор перед событием {} ({})", n + 1, clock(*at, rec.gates())), team: team as u8 + 1, at: *at, samples: before.len() as u32, cells });
        }
    }
    out.teams(M, Outline { id: "objective_vision", title: "Обзор перед событием карты", about: "Какую долю проходимой карты сторона видела в среднем за 30 секунд до событий карты.", unit: Unit::Percent, better: Better::More, main: true }, |t| mean(&seen[t as usize]));
    out.miss(M, "Невидимость", "Обзор считается по земле, на которой стоит герой: скрытный герой, на которого смотрят, но не видят, считается видимым.");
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
