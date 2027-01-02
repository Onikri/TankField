//! One observation per side, before any hero on it acts. Each observation contains
//! only what was visible then. All mutable decisions travel with captain::Memory.
use super::*;
#[path = "focus.rs"] mod focus;
use super::super::super::super::LOOP;

const CLOSE: f32 = 12.0;
const TWO: u32 = 32;
const FOUR: u32 = 64;
const FORGET: u32 = 80;
const STEP: f32 = 1.0 / A_SECOND;

#[derive(Clone, Copy, Default)]
struct Risk {
    soon: f32,
    later: f32,
    nearby: usize,
    missing: usize,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Intent {
    #[default]
    Away,
    Start,
    Wait,
    Retreat,
    Camp,
    Help,
    Soak,
    Follow,
}

#[derive(Clone, Copy, Default)]
struct Call {
    risk: Risk,
    retreat_until: u32,
    target: u32,
    tag: u32,
    intent: Intent,
    at: [f32; 2],
}

#[derive(Clone, Copy)]
struct Enemy {
    seen: u32,
    body: Body,
    speed: f32,
    period: f32,
    blow: f32,
    burst: f32,
    cast_range: f32,
}

#[derive(Clone, Default)]
pub(super) struct Team {
    calls: [Call; 11],
    enemies: [Option<Enemy>; 11],
    home: [f32; 2],
    other: [f32; 2],
    objective: Option<[f32; 2]>,
    trade: bool,
    lane: Option<usize>,
    rotate_at: u32,
    scout: Option<([f32; 2], u32, [u8; 2])>,
    seen_empty: Vec<([f32; 2], u32)>,
}

static DAMAGE_BY_ABILITY: std::sync::LazyLock<HashMap<&str, f32>> = std::sync::LazyLock::new(|| {
    include_str!("../damage.tsv").lines().filter_map(|line| {
        let (name, value) = line.split_once('\t')?;
        Some((name, number(value)))
    }).collect()
});

unsafe fn enemy(body: Body, now: u32) -> Enemy {
    let tag = body.tag;
    let cell = &(tag as u64) as *const u64 as u64;
    let mut burst = 0.0;
    let mut cast_range = 0.0f32;
    // The catalog gives the potential of a visible hero, not his private cooldowns.
    let scale = 1.04f32.powi(level(tag).clamp(0, 30));
    for k in 1..=native(ABILITIES_OF, &[cell]) as u64 {
        let name = string(passing(native(ABILITY_OF, &[cell, k]) as u64) as u32);
        let Some(&amount) = DAMAGE_BY_ABILITY.get(name.as_str()) else { continue };
        let Some(hit) = super::super::strike(&name).filter(|s| !s.helps) else { continue };
        let range = match hit.figure {
            Figure::Unit { range } | Figure::Circle { range, .. } => range,
            Figure::Line { long, .. } | Figure::Cone { long, .. } => long,
            Figure::Around { radius } => radius,
        };
        cast_range = cast_range.max(range);
        burst += amount * scale;
    }
    let armed = native(WEAPONS, &[cell]) != 0;
    Enemy {
        seen: now, body, burst, cast_range,
        speed: property(tag, SPEED),
        period: if armed { period(cell).max(STEP) } else { 1.0 },
        blow: if armed { native(DAMAGE, &[cell, 1, 0, 0]) as i32 as f32 / 4096.0 } else { 0.0 },
    }
}

impl Enemy {
    fn damage(&self, me: &Body, now: u32, horizon: u32) -> f32 {
        let elapsed = (now - self.seen) as f32 * STEP;
        let time = horizon as f32 * STEP;
        let distance = (gap(me, &self.body) - elapsed * self.speed).max(0.0);
        let reach = |range: f32| (distance - range).max(0.0) / self.speed.max(0.1);
        let attacks = ((time - reach(self.body.reach)) / self.period).max(0.0);
        // Share fire between the heroes in range at the caller. A lost contact
        // contributes only possible weapon fire, never a newly observed cast.
        let spell = if elapsed == 0.0 && reach(self.cast_range) < time { self.burst } else { 0.0 };
        attacks * self.blow + spell
    }
}

impl Team {
    pub(super) const EMPTY: Self = Self {
        calls: [Call { risk: Risk { soon: 0.0, later: 0.0, nearby: 0, missing: 0 }, retreat_until: 0,
            target: 0, tag: 0, intent: Intent::Away, at: [0.0; 2] }; 11],
        enemies: [None; 11], home: [0.0; 2], other: [0.0; 2],
        objective: None, trade: false, lane: None, rotate_at: 0, scout: None, seen_empty: Vec::new(),
    };

    pub(super) fn leaving(&self, player: u8) -> bool {
        self.calls[player as usize].retreat_until > unsafe { LOOP }
    }

    pub(super) unsafe fn observe(&mut self, side: bool, player: u8, sky: &Sky, now: u32) {
        let n = numbers(side);
        self.home = home(player);
        self.other = home(if side { 1 } else { 6 });
        let ours = heroes(None, side, [0.0; 2], 9999.0);
        let visible = heroes(Some(player), !side, [0.0; 2], 9999.0);
        let mut missing = 0;
        for p in (1..=10).filter(|p| red(*p) == Some(!side)) {
            let old = &mut self.enemies[p as usize];
            let Some(tag) = fighter(p).filter(|t| there(*t).is_ok() && native(UNIT_ALIVE, &[&(*t as u64) as *const u64 as u64]) != 0) else {
                *old = None;
                continue;
            };
            if let Some(b) = visible.iter().find(|b| b.tag == tag) {
                *old = Some(enemy(*b, now));
            } else if old.is_none_or(|e| now - e.seen >= FORGET) {
                *old = None;
                missing += 1;
            }
        }
        for p in (1..=10).filter(|p| red(*p) == Some(side)) {
            let Some(me) = ours.iter().find(|b| fighter(p) == Some(b.tag)) else {
                self.calls[p as usize] = Call::default();
                continue;
            };
            let mut risk = Risk { missing, ..Risk::default() };
            for e in self.enemies.iter().flatten() {
                let distance = away(e.body.at, me.at);
                let age = (now - e.seen) as f32 * STEP;
                if distance > CLOSE + e.speed * age { continue }
                if age == 0.0 { risk.nearby += 1 } else { risk.missing += 1 }
                let allies = ours.iter().filter(|o| away(o.at, e.body.at) < CLOSE).count().max(1);
                risk.soon += e.damage(me, now, TWO) / allies as f32;
                risk.later += e.damage(me, now, FOUR) / allies as f32;
            }
            for w in sky.walls.iter().filter(|w| w.red != side && away(w.at, me.at) < w.reach + me.radius + w.radius) {
                if target_of(w.tag) == me.tag {
                    let dps = hurts(w.tag);
                    risk.soon += 2.0 * dps;
                    risk.later += 4.0 * dps;
                }
            }
            let lost = me.part < 0.71 && risk.later >= me.life && risk.nearby > 0;
            let alone = !ours.iter().any(|o| o.tag != me.tag && away(o.at, me.at) < CLOSE);
            let exposed = n.escort > 0.0 && alone && self.deep(me.at)
                && (risk.nearby >= 2 || risk.missing >= 2 && away(me.at, self.home) > away(me.at, self.other) + CLOSE);
            let call = &mut self.calls[p as usize];
            call.risk = risk;
            call.tag = me.tag;
            call.at = me.at;
            let threatened = risk.soon >= me.life && (risk.nearby >= 2 || me.part < 0.39) || lost && alone;
            if n.guard > 0.0 && threatened || exposed {
                call.retreat_until = now + 16;
            }
            if says() && now % 160 == 0 && risk.nearby > 0 {
                eprintln!("RISK {now} {p} life {:.0} in 2s {:.0} in 4s {:.0} seen {} missing {} until {}",
                    me.life, risk.soon, risk.later, risk.nearby, risk.missing, call.retreat_until);
            }
        }
    }

    /// Goals come from the map's own announcement. Select one destination even
    /// when the map offers different altars to different members of the team.
    unsafe fn objective(&self, men: &[Man]) -> Option<([f32; 2], usize, bool)> {
        let mut candidates = Vec::new();
        for m in men {
            let Some(g) = there(m.tag).ok().and_then(|u| goal(u)) else { continue };
            if !matches!(g.kind, INTERACT | BEACON) || g.unit == 0 { continue }
            let name = string(passing(native(UNIT_TYPE, &[&(g.unit as u64) as *const u64 as u64]) as u64) as u32);
            let rule = include_str!("../objectives.tsv").lines().find_map(|line| {
                let mut fields = line.split('\t');
                let prefix = fields.next()?;
                let kind = fields.next()?.parse::<u32>().ok()?;
                if kind != g.kind || prefix != "*" && !name.starts_with(prefix) { return None }
                Some((fields.next()?.parse::<usize>().ok()?, fields.next()? == "1"))
            });
            let Some((size, trade)) = rule.filter(|r| r.0 > 0) else { continue };
            let score = men.iter().map(|o| away(o.at, g.at)).sum::<f32>();
            let held = self.objective == Some(g.at);
            candidates.push((held, score, g.at, size, trade));
        }
        candidates.into_iter().min_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, _, at, size, trade)| (at, size, trade))
    }

    pub(super) unsafe fn assign(&mut self, side: bool, men: &[Man], fronts: &[Front], seen: &[(u8, Sight)],
        tier: usize, theirs: usize, alive: usize, old: &[Option<Job>; 11], jobs: &mut [Option<Do>; 11], now: u32, sky: &Sky) {
        let n = numbers(side);
        let ways = lanes();
        let mut ready: Vec<_> = men.iter().filter(|m| !self.leaving(m.player) && !has(m.tag, RESTS)
            && m.part > 0.35 && (!m.busy || there(m.tag).ok().and_then(|u| goal(u)).is_some_and(|g| matches!(g.kind, BEACON | INTERACT)))).collect();
        let event = if n.objectives > 0.0 { self.objective(men) } else { None };
        if let Some((at, size, trade)) = event {
            let against = seen.iter().filter(|s| away(s.1.at, at) < CLOSE && now - s.1.when < FOUR).count();
            let behind = ready.len() < against || tier < theirs && ready.len() <= alive;
            if self.objective != Some(at) { self.trade = false }
            self.objective = Some(at);
            self.trade = trade && (behind || self.trade && ready.len() <= against);
            if !self.trade {
                // Frontline and healer keep the same objective. The last member
                // can finish a remote wave when there are two simultaneous goals.
                ready.sort_by(|a,b| {
                    let cost = |m: &Man| away(m.at, at) - if matches!(m.role, Role::Tank | Role::Healer) { RIDES } else { 0.0 };
                    cost(a).total_cmp(&cost(b)).then(a.player.cmp(&b.player))
                });
                let eyes: Vec<_> = seen.iter().map(|s| s.1.at).collect();
                let far = away(self.home, at).max(0.1);
                let rear = |d: f32| std::array::from_fn(|i| at[i] + (self.home[i] - at[i]) * d / far);
                let front = rear(3.0);
                let previous = old.iter().flatten().find_map(|j| match j.what {
                    Do::Stage(point, stand) if point == at && away(stand, front) < 6.0 => Some(stand),
                    _ => None,
                });
                let front = previous.or_else(|| bush(front, 5.0, &eyes)).unwrap_or(front);
                for m in ready.iter().take(size) {
                    if n.rotation > 0.0 && m.role != Role::Tank && m.role != Role::Healer && away(m.at, at) > RIDES {
                        let pressing = fronts.iter().enumerate().any(|(k,f)| f.their_front.is_some_and(|t|
                            t < f.wall + WAVE && away(m.at, on_the_lane(&ways[k],side,t)) < CLOSE));
                        if pressing { continue }
                    }
                    let stand = if m.role == Role::Tank { front } else { rear(6.0) };
                    jobs[m.player as usize] = Some(Do::Stage(at, stand));
                }
                return;
            }
        } else {
            self.objective = None;
            self.trade = false;
        }
        if n.timing > 0.0 && event.is_none() {
            self.camps(side, sky, &ready, ways, fronts, seen, jobs, now);
        } else {
            self.scout = None;
        }
        if n.squad <= 0.0 { return }
        // Keep the previous lane while the wave is being cleared. Do not scatter
        // the tank, healer and one damage dealer among three different jobs.
        let at = |k: usize| on_the_lane(&ways[k], side, fronts[k].at());
        let need = |k: usize| {
            let f = &fronts[k];
            let d = ready.iter().map(|m| away(m.at, at(k))).fold(f32::MAX, f32::min);
            let pressure = if f.their_front.is_some_and(|t| t < f.wall + WAVE) { RIDES } else { 0.0 };
            let trade = self.objective.filter(|_| self.trade).map_or(0.0, |event| away(event, at(k)));
            pressure + trade - d + if f.their_front.is_some() { CLOSE } else { 0.0 }
        };
        let emergency = fronts.iter().any(|f| f.their_front.is_some_and(|t| t < f.wall + WAVE));
        if self.lane.is_none() || now >= self.rotate_at || emergency && n.rotation > 0.0 {
            self.lane = (0..ways.len()).max_by(|a, b| need(*a).total_cmp(&need(*b)));
            self.rotate_at = now + if n.rotation > 0.0 { 20 * 16 } else { FOUR };
        }
        let Some(main) = self.lane else { return };
        let mut free: Vec<_> = ready.into_iter().filter(|m| {
            self.trade || !matches!(jobs[m.player as usize], Some(Do::Camp(_) | Do::Gank(..) | Do::Back(_) | Do::Join(..)))
        }).collect();
        if n.rotation > 0.0 {
            // Do not call the last defender away from a wave for a short skirmish.
            for k in 0..ways.len() {
                let f = &fronts[k];
                if f.their_front.is_none() || men.iter().any(|m| away(m.at, at(k)) < CLOSE && !self.leaving(m.player)) { continue }
                if let Some(m) = men.iter().filter(|m| !m.busy && !self.leaving(m.player) && m.part > 0.4 && m.role != Role::Healer)
                    .filter(|m| matches!(old[m.player as usize], Some(Job { what: Do::Lane(l, _), .. }) if l as usize == k))
                    .filter(|m| matches!(jobs[m.player as usize], Some(Do::Join(..) | Do::Gank(..))))
                    .min_by(|a,b| away(a.at, at(k)).total_cmp(&away(b.at, at(k)))) {
                    jobs[m.player as usize] = Some(Do::Lane(k as u8, Style::Cover));
                }
            }
        }
        for k in (0..ways.len()).filter(|k| *k != main) {
            if free.len() <= 2 { break }
            let cost = |m: &Man| {
                let stays = matches!(old[m.player as usize], Some(Job { what: Do::Lane(l, _), .. }) if l as usize == k);
                away(m.at, at(k)) - if stays { RIDES } else { 0.0 } - if m.role == Role::Bruiser { CLOSE } else { 0.0 }
            };
            let solo = free.iter().enumerate().filter(|(_,m)| !matches!(m.role, Role::Tank | Role::Healer))
                .min_by(|a,b| cost(a.1).total_cmp(&cost(b.1))).map(|(i,_)| i);
            if let Some(i) = solo {
                let m = free.remove(i);
                jobs[m.player as usize] = Some(Do::Lane(k as u8, Style::Cover));
            }
        }
        for m in free {
            jobs[m.player as usize] = Some(Do::Lane(main as u8, Style::Clear));
        }
    }

    /// A neutral map icon gives a destination, not the guards' hidden health.
    /// Recheck on arrival, abandon an empty site and leave a defender per wave.
    fn camps(&mut self, side: bool, sky: &Sky, ready: &[&Man], ways: &[Vec<[f32; 2]>], fronts: &[Front], seen: &[(u8, Sight)],
        jobs: &mut [Option<Do>; 11], now: u32) {
        self.seen_empty.retain(|(_, since)| now - *since < 60 * 16);
        let safe = |at| seen.iter().all(|s| away(s.1.at, at) > RIDES || now - s.1.when >= FORGET);
        let neutral = |at| sky.flags.iter().any(|f| f.0.is_none() && f.1 == at)
            && !sky.flags.iter().any(|f| f.0.is_some() && away(f.1, at) < 3.0);
        if let Some((at, since, pair)) = self.scout {
            let here = ready.iter().any(|m| pair.contains(&m.player) && away(m.at, at) <= 3.0);
            let empty = here && !sky.guards.iter().any(|g| away(g.at, at) < 11.0);
            if empty && now - since > 10 * 16 && !sky.flags.iter().any(|f| f.0.is_some() && away(f.1, at) < 3.0) {
                // Allow time to capture a flag if this was a completed fight.
                if now - since > 30 * 16 { self.seen_empty.push((at, now)) }
            }
            if neutral(at) && safe(at) && now - since < 45 * 16 && pair.iter().all(|p| ready.iter().any(|m| m.player == *p)) {
                for p in pair { jobs[p as usize] = Some(Do::Camp(at)) }
                return;
            }
            self.scout = None;
        }
        if now < 60 * 16 || ready.len() < 5 || fronts.iter().any(|f| f.their_front.is_some_and(|t| t < f.wall + WAVE)) { return }
        let mut best = None;
        for flag in sky.flags.iter().filter(|f| f.0.is_none()) {
            let at = flag.1;
            if self.deep(at) || !neutral(at) || !safe(at) || self.seen_empty.iter().any(|e| e.0 == at) { continue }
            let mut candidates: Vec<_> = ready.iter().filter(|m| m.part > 0.71 && m.role != Role::Healer
                && away(m.at, at) < RIDES && matches!(jobs[m.player as usize], Some(Do::Lane(..)))).collect();
            candidates.sort_by(|a,b| b.hurts.total_cmp(&a.hurts).then(a.player.cmp(&b.player)));
            if candidates.len() < 2 { continue }
            let pair = [candidates[0].player, candidates[1].player];
            let covered = fronts.iter().enumerate().all(|(k,f)| f.their_front.is_none_or(|t| {
                let wave = on_the_lane(&ways[k], side, t);
                ready.iter().any(|m| !pair.contains(&m.player) && away(m.at, wave) < RIDES)
            }));
            if !covered { continue }
            let cost = away(candidates[0].at, at) + away(candidates[1].at, at);
            if best.is_none_or(|(d,_,_)| cost < d) { best = Some((cost, at, pair)) }
        }
        if let Some((_, at, pair)) = best {
            self.scout = Some((at, now, pair));
            for p in pair { jobs[p as usize] = Some(Do::Camp(at)) }
        }
    }

    pub(super) unsafe fn publish(&mut self, men: &[Man], jobs: &[Option<Do>; 11], now: u32, side: bool, sky: &Sky, our_tier: usize, their_tier: usize) {
        let old = self.calls;
        for m in men {
            let i = m.player as usize;
            let intent = if self.leaving(m.player) || has(m.tag, RESTS) { Intent::Retreat } else {
                match jobs[i] {
                    Some(Do::Back(_)) => Intent::Retreat,
                    Some(Do::Stage(..) | Do::Gank(..) | Do::Guard(..)) => Intent::Wait,
                    Some(Do::Camp(_)) => Intent::Camp,
                    Some(Do::Join(..)) => Intent::Help,
                    Some(Do::With(_)) => Intent::Follow,
                    Some(Do::Lane(..)) => Intent::Soak,
                    None => Intent::Away,
                }
            };
            self.calls[i].intent = intent;
            self.calls[i].target = 0;
        }
        if numbers(side).volley > 0.0 {
            self.coordinate(men, &old, now, side, sky, our_tier, their_tier);
        }
        if says() && now % 160 == 0 {
            for m in men {
                let call = self.calls[m.player as usize];
                eprintln!("CALL {now} {} {:?} {} {:?}", m.player, call.intent, call.target, jobs[m.player as usize]);
            }
        }
    }

    fn deep(&self, at: [f32; 2]) -> bool {
        away(at, self.home) > away(at, self.other)
    }
}

unsafe fn team(player: u8) -> &'static Team {
    &(*std::ptr::addr_of!(MEMORY)).teams[red_side(player) as usize]
}

pub(in super::super) unsafe fn target(tag: u32, side: bool) -> u32 {
    if numbers(side).volley <= 0.0 { return 0 }
    let team = &(*std::ptr::addr_of!(MEMORY)).teams[side as usize];
    team.calls.iter().find(|c| c.tag == tag).map_or(0, |c| c.target)
}

pub(in super::super) unsafe fn waiting(player: u8, me: &Body, foes: &[Body], ours: &[Body]) -> bool {
    let n = numbers(red_side(player));
    if n.squad <= 0.0 && n.objectives <= 0.0 { return false }
    let team = team(player);
    let Some(job) = (*std::ptr::addr_of!(MEMORY)).jobs[player as usize] else { return false };
    let at = match job.what {
        Do::Stage(at, _) if n.objectives > 0.0 => at,
        Do::Gank(_, at) if n.squad > 0.0 => at,
        _ => return false,
    };
    if foes.iter().any(|f| gap(me, f) < f.reach + 1.0) { return false }
    let present = ours.iter().filter(|o| away(o.at, at) < CLOSE && team.calls.iter().any(|c| c.tag == o.tag && c.intent != Intent::Retreat)).count();
    let needed = if matches!(job.what, Do::Gank(..)) { 2 } else { 3 };
    present < needed && !team.calls.iter().any(|c| c.intent == Intent::Start && away(c.at, at) < CLOSE)
}

pub(in super::super) unsafe fn can_advance(player: u8, me: &Body, at: [f32; 2], ours: &[Body]) -> bool {
    if numbers(red_side(player)).escort <= 0.0 { return true }
    let team = team(player);
    let risk = team.calls[player as usize].risk;
    if risk.missing + risk.nearby < 2 || !team.deep(at) || away(at, team.home) <= away(me.at, team.home) {
        return true;
    }
    ours.iter().any(|o| o.tag != me.tag && away(o.at, at) < CLOSE)
}

pub(in super::super) unsafe fn withdraw(player: u8, me: &Body, foes: &[Body], sky: &Sky) -> Option<Next> {
    let side = red_side(player);
    let n = numbers(side);
    if n.guard <= 0.0 && n.escort <= 0.0 { return None }
    let team = team(player);
    if !team.leaving(player) { return None }
    // At low health, let the existing hearth logic continue the trip once clear.
    if has(me.tag, RESTS) && foes.is_empty() { return None }
    if me.part < 0.25 && !has(me.tag, RESTS) { set(me.tag, RESTS, true) }
    // Retreat to the nearest friendly structure behind us, without crossing
    // an enemy to get there. The engine finds the route around terrain.
    let safe = sky.towers.iter().filter(|t| t.0 == side && away(t.1, team.home) < away(me.at, team.home))
        .filter(|t| foes.iter().all(|f| away(f.at, t.1) > away(me.at, t.1)))
        .min_by(|a, b| away(a.1, me.at).total_cmp(&away(b.1, me.at)));
    let to = safe.map_or(team.home, |t| t.1);
    if away(me.at, to) < 3.0 && foes.is_empty() { return Some(Next::Wait) }
    Some(Next::Go(to))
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
