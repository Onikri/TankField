//! E. Space: who gets where first, three in one circle, ways out.
use crate::context::*;
use crate::recording::HEROIC;
use crate::report::*;
use crate::telemetry::*;

const M: Module = Module::Space;
/// How often the whole map is asked for: every half second.
const EVERY: Tick = 8;
const SIDE: usize = 128;

pub fn tell(c: &Context, out: &mut Report) {
    control(c, out);
    clumps(c, out);
    retreat(c, out);
}
/// The time to every square of 2 x 2 cells from the nearest of these (place, cells a second) over the ground one can walk on, in 1/64 s;
/// by buckets, as the ways are short and whole. `field` is given to be used again.
struct Reach { field: Vec<u16>, buckets: Vec<Vec<(u16, u16)>> }
impl Reach {
    fn new() -> Self { Self { field: vec![u16::MAX; SIDE * SIDE], buckets: vec![Vec::new(); 4096] } }
    fn from(&mut self, c: &Context, all: &[([f32; 2], f32)]) {
        self.field.fill(u16::MAX);
        self.buckets.iter_mut().for_each(Vec::clear);
        let speeds: Vec<(usize, usize)> = all.iter().map(|a| { let one = 2.0 / a.1.max(0.5) * 64.0; (one.round() as usize, (one * std::f32::consts::SQRT_2).round() as usize) }).collect();
        // who arrives first walks on with its own speed
        let mut who = vec![0u8; SIDE * SIDE];
        for (k, (at, _)) in all.iter().enumerate() { let s = at[1] as usize / 2 * SIDE + at[0] as usize / 2; if s < SIDE * SIDE { self.field[s] = 0; who[s] = k as u8; self.buckets[0].push((s as u16, k as u16)) } }
        for t in 0..self.buckets.len() {
            while let Some((s, k)) = self.buckets[t].pop() {
                let s = s as usize;
                if self.field[s] as usize != t || who[s] as u16 != k { continue }
                let (x, y) = (s % SIDE, s / SIDE);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= SIDE as i32 || ny >= SIDE as i32 { continue }
                    let n = ny as usize * SIDE + nx as usize;
                    if !c.ground[n] { continue }
                    let step = speeds[k as usize];
                    let then = t + if dx != 0 && dy != 0 { step.1 } else { step.0 };
                    if then < self.buckets.len() && then < self.field[n] as usize { self.field[n] = then as u16; who[n] = k as u8; self.buckets[then].push((n as u16, k)) }
                }
            }
        }
    }
}
fn control(c: &Context, out: &mut Report) {
    let rec = c.rec;
    if c.ground.len() != SIDE * SIDE || !c.ground.contains(&true) { out.miss(M, "Контроль карты", "В данных матча нет проходимости."); return }
    let (mut a, mut b) = (Reach::new(), Reach::new());
    let walkable: Vec<usize> = (0..SIDE * SIDE).filter(|k| c.ground[*k]).collect();
    let (mut sum, mut n, mut curve) = ([0.0f64; 2], 0.0, Vec::new());
    let mut around = [[0.0f64; 2]; 10];
    let first = rec.gates().div_ceil(EVERY) * EVERY;
    for t in (first..rec.end()).step_by(EVERY as usize) {
        let of = |team: u8| rec.of_team(team).map(|p| rec.hero(p, t)).filter(|h| h.alive).map(|h| (h.at, h.arms.speed)).collect::<Vec<_>>();
        a.from(c, &of(0));
        b.from(c, &of(1));
        let first = walkable.iter().filter(|k| a.field[**k] < b.field[**k]).count() as f64;
        let second = walkable.iter().filter(|k| b.field[**k] < a.field[**k]).count() as f64;
        let all = (first + second).max(1.0);
        sum = [sum[0] + first / all, sum[1] + second / all];
        n += 1.0;
        if t % (SECOND * 5) < EVERY { curve.push((first / all * 1000.0).round() as f32 / 1000.0) }
        for p in (1..=10u8).filter(|p| rec.role(*p) == "RangedAssassin") {
            let h = rec.hero(p, t);
            if !h.alive { continue }
            let (own, other) = if rec.team(p) == Some(0) { (&a.field, &b.field) } else { (&b.field, &a.field) };
            let r = (c.set.around / 2.0) as i32;
            let (x, y) = (h.at[0] as i32 / 2, h.at[1] as i32 / 2);
            for ny in (y - r).max(0)..=(y + r).min(SIDE as i32 - 1) { for nx in (x - r).max(0)..=(x + r).min(SIDE as i32 - 1) {
                let k = ny as usize * SIDE + nx as usize;
                if (nx - x).pow(2) + (ny - y).pow(2) > r * r || !c.ground[k] { continue }
                around[p as usize - 1][1] += 1.0;
                around[p as usize - 1][0] += (own[k] <= other[k]) as u8 as f64;
            } }
        }
    }
    out.teams(M, Outline { id: "space", title: "Контроль карты", about: "Какой доли карты сторона достигнет раньше врага пешком, с нынешней скоростью каждого героя. Считается каждые полсекунды.", unit: Unit::Percent, better: Better::More, main: true }, |t| (n > 0.0).then(|| 100.0 * sum[t as usize] / n));
    out.players(M, Outline { id: "carry_space", title: "Безопасное место вокруг стрелка", about: "Доля земли в 10 клетках вокруг стрелка, куда свои успевают не позже врага.", unit: Unit::Percent, better: Better::More, main: false }, |p| percent(around[p as usize - 1][0], around[p as usize - 1][1]));
    out.series.push(Series { id: "space".into(), module: M, title: "Контроль карты первой стороной".into(), unit: Unit::Percent, every: SECOND * 5, first, values: curve });
    out.miss(M, "Рывки в контроле карты", "Время считается по скорости героя в эту секунду, верхом она уже учтена. Рывки и прыжки не добавлены: их длина в данных задана по-разному для каждой способности.");
}
/// Three of a side inside the circle of an enemy's ultimate that is ready and reaches there.
fn clumps(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut inside, mut fighting) = ([0.0f64; 10], [0.0f64; 10]);
    let threats: Vec<(PlayerId, Tick, usize, f32, f32)> = (1..=10u8).filter_map(|p| { let (since, k) = rec.heroic(p)?; let a = &rec.source.catalog.abilities[k]; (a.slot == HEROIC && a.radius > 0.0 && a.radius < 30.0).then(|| (p, since, k, a.radius, if a.range < 100.0 { a.range } else { c.sight(p) })) }).collect();
    for team in 0..2u8 {
        let mut run: Option<(Tick, Tick, Vec<PlayerId>, PlayerId)> = None;
        for t in (rec.gates()..rec.end()).step_by(4) {
            let own: Vec<(PlayerId, [f32; 2])> = rec.of_team(team).map(|p| (p, rec.hero(p, t))).filter(|h| h.1.alive).map(|h| (h.0, h.1.at)).collect();
            for (p, _) in &own { if c.fighting(*p, t) { fighting[*p as usize - 1] += 1.0 } }
            let mut worst: Option<(Vec<PlayerId>, PlayerId)> = None;
            for (enemy, since, ability, radius, range) in threats.iter().filter(|x| rec.team(x.0) == Some(1 - team) && x.1 <= t) {
                let e = rec.hero(*enemy, t);
                if !e.alive || !rec.heroic_ready(*enemy, *ability, t) { continue }
                // a circle that holds the most holds two on its edge or has one in the middle
                for (i, (_, a)) in own.iter().enumerate() { for (_, b) in &own[i..] {
                    let d = far(*a, *b);
                    if d > 2.0 * radius { continue }
                    let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    let h = (radius * radius - d * d / 4.0).max(0.0).sqrt();
                    let side = if d > 0.0 { [(b[1] - a[1]) / d * h, (a[0] - b[0]) / d * h] } else { [0.0; 2] };
                    for s in [0.0f32, 1.0, -1.0] {
                        let at = [middle[0] + side[0] * s, middle[1] + side[1] * s];
                        if far(at, e.at) > *range { continue }
                        let within: Vec<PlayerId> = own.iter().filter(|o| far(o.1, at) <= radius + 0.01).map(|o| o.0).collect();
                        if within.len() >= 3 && worst.as_ref().is_none_or(|w| within.len() > w.0.len()) { worst = Some((within, *enemy)) }
                    }
                } }
            }
            if let Some((who, enemy)) = worst {
                for p in &who { if c.fighting(*p, t) { inside[*p as usize - 1] += 1.0 } }
                run = Some(match run.take() { Some(r) if t <= r.1 + SECOND => (r.0, t, if who.len() > r.2.len() { who } else { r.2 }, r.3), old => { if let Some(r) = old { told(c, out, team, r) } (t, t, who, enemy) } });
            }
        }
        if let Some(r) = run { told(c, out, team, r) }
    }
    fn told(c: &Context, out: &mut Report, team: u8, r: (Tick, Tick, Vec<PlayerId>, PlayerId)) {
        if r.1 - r.0 < 2 * SECOND || !r.2.iter().any(|p| c.fighting(*p, r.0)) { return }
        out.moments.push(Moment { id: "clump".into(), module: M, at: r.0, until: r.1, team: team + 1, players: r.2.clone(), place: Some(c.rec.hero(r.2[0], r.0).at), title: "Кучно под героическую".into(), detail: format!("{} героя стояли {:.0} с в одном круге готовой способности врага ({}).", r.2.len(), seconds(r.1 - r.0), c.name(r.3)), weight: seconds(r.1 - r.0) * r.2.len() as f64, values: [("heroes".to_owned(), r.2.len() as f64), ("seconds".to_owned(), round(seconds(r.1 - r.0)))].into() });
    }
    out.players(M, Outline { id: "clumped", title: "Кучность в бою", about: "Доля времени боя, когда герой стоял ещё с двумя союзниками в круге готовой героической способности врага, достававшей туда.", unit: Unit::Percent, better: Better::Less, main: true }, |p| (fighting[p as usize - 1] >= 40.0).then(|| percent(inside[p as usize - 1], fighting[p as usize - 1])).flatten());
}
/// The part of the ways around a hero it can still take: ground to walk on, out of the enemy's towers, and no enemy there before it.
pub fn ways(c: &Context, player: PlayerId, t: Tick) -> f64 {
    const RAYS: usize = 36;
    let rec = c.rec;
    let (h, team) = (rec.hero(player, t), rec.team(player).unwrap_or(0));
    let enemies: Vec<([f32; 2], f32)> = rec.of_team(1 - team).map(|p| rec.hero(p, t)).filter(|e| e.alive).map(|e| (e.at, e.arms.speed.max(0.5))).collect();
    let towers: Vec<_> = rec.structures.iter().filter(|s| s.team != team && s.range > 0.0 && s.stands(t) && far(s.place, h.at) <= s.range + c.set.around).collect();
    let free = (0..RAYS).filter(|k| {
        let angle = *k as f32 / RAYS as f32 * std::f32::consts::TAU;
        (1..=c.set.around as usize).all(|d| {
            let at = [h.at[0] + angle.cos() * d as f32, h.at[1] + angle.sin() * d as f32];
            c.free(at) && !towers.iter().any(|s| far(s.place, at) <= s.range) && !enemies.iter().any(|e| far(e.0, at) / e.1 < d as f32 / h.arms.speed.max(0.5))
        })
    }).count();
    100.0 * free as f64 / RAYS as f64
}
fn retreat(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let mut all: [Vec<f64>; 10] = Default::default();
    for clash in &c.clashes { for t in (clash.from..=clash.until).step_by(SECOND as usize) { for p in &clash.players { if rec.hero(*p, t).alive { all[*p as usize - 1].push(ways(c, *p, t)) } } } }
    out.players(M, Outline { id: "retreat", title: "Пути отхода в бою", about: "Какая часть направлений вокруг героя свободна в среднем: на 10 клеток нет стен, башен врага и врага, который окажется там раньше.", unit: Unit::Percent, better: Better::More, main: true }, |p| mean(&all[p as usize - 1]));
    let mut before: [Vec<f64>; 10] = Default::default();
    for (at, player, _, _) in rec.deaths() { before[player as usize - 1].push(ways(c, player, at.saturating_sub(ticks(2.0)))) }
    out.players(M, Outline { id: "retreat_death", title: "Пути отхода перед смертью", about: "То же за две секунды до смерти героя.", unit: Unit::Percent, better: Better::Neither, main: false }, |p| mean(&before[p as usize - 1]));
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
