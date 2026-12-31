//! A. Experience left on the ground, camps against the events of the map, time that gave nothing, where the waves stand.
use crate::context::*;
use crate::recording::index;
use crate::report::*;
use crate::telemetry::*;
use std::collections::{BTreeMap, HashMap, HashSet};

const M: Module = Module::Macro;

pub fn tell(c: &Context, out: &mut Report) {
    soak(c, out);
    camps(c, out);
    idle(c, out);
    waves(c, out);
}
/// The hero whose lane it is: who of the side took the last globe there before.
fn keeper(c: &Context, team: u8, lane: usize, at: Tick) -> Option<PlayerId> {
    c.globes.iter().filter(|g| g.team == team && g.lane == Some(lane)).filter_map(|g| g.taken).filter(|t| t.0 <= at).max_by_key(|t| t.0).map(|t| t.1)
}
fn soak(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let (mut own, mut sides, mut why) = ([0.0f64; 10], [0.0f64; 2], [[0.0f64; 3]; 2]);
    // globes of one lane and side lost one after another are one moment
    struct Run { from: Tick, until: Tick, team: u8, lane: usize, xp: f64, n: usize, reason: usize, keeper: Option<PlayerId>, place: [f32; 2] }
    let mut runs: Vec<Run> = Vec::new();
    for g in c.globes.iter().filter(|g| rec.lost.iter().any(|l| l.team == g.team && l.place == g.place && l.tick == g.at + 96)) {
        let (Some(lane), xp) = (g.lane, g.xp as f64) else { continue };
        let keeper = keeper(c, g.team, lane, g.at);
        let reason = match keeper { Some(k) if !rec.hero(k, g.at).alive => 0, Some(k) if c.fighting(k, g.at) => 1, _ => 2 };
        sides[g.team as usize] += xp;
        why[g.team as usize][reason] += xp;
        if let Some(k) = keeper.and_then(index) { own[k] += xp }
        match runs.iter_mut().rev().find(|r| (r.team, r.lane, r.reason, r.keeper) == (g.team, lane, reason, keeper) && g.at <= r.until + ticks(15.0)) {
            Some(r) => { r.until = g.at; r.xp += xp; r.n += 1 }
            None => runs.push(Run { from: g.at, until: g.at, team: g.team, lane, xp, n: 1, reason, keeper, place: g.place }),
        }
    }
    out.players(M, Outline { id: "missed_soak", title: "Упущенный опыт", about: "Опыт сфер, которые пролежали свои 6 секунд и исчезли на линии, где этот герой собирал последним.", unit: Unit::Points, better: Better::Less, main: true }, |p| Some(own[p as usize - 1]));
    out.teams(M, Outline { id: "missed_soak_team", title: "Упущенный опыт", about: "Весь опыт исчезнувших сфер стороны.", unit: Unit::Points, better: Better::Less, main: true }, |t| Some(sides[t as usize]));
    for (k, (id, title)) in [("missed_soak_death", "Потеряно: герой линии мёртв"), ("missed_soak_fight", "Потеряно: герой линии в бою"), ("missed_soak_rotation", "Потеряно: герой линии ушёл")].into_iter().enumerate() {
        out.teams(M, Outline { id, title, about: "Часть упущенного опыта с этой причиной.", unit: Unit::Points, better: Better::Less, main: false }, |t| Some(why[t as usize][k]));
    }
    for r in runs.iter().filter(|r| r.n >= 3) {
        let reason = ["герой линии был мёртв", "герой линии был в бою", "герой линии ушёл"][r.reason];
        out.moments.push(Moment { id: "missed_soak".into(), module: M, at: r.from, until: r.until, team: r.team + 1, players: r.keeper.into_iter().collect(), place: Some(r.place), title: format!("Не собран опыт: {}", rec.lanes[r.lane].name.to_lowercase()), detail: format!("Сфер: {}, опыта: {:.0}; {reason}.", r.n, r.xp), weight: r.xp, values: [("xp".to_owned(), round(r.xp)), ("globes".to_owned(), r.n as f64)].into() });
    }
}
fn camps(c: &Context, out: &mut Report) {
    let (rec, game) = (c.rec, &c.rec.source.game);
    let places: HashMap<i32, [f32; 2]> = game.named("JungleCampInit").map(|s| (s.number("CampID") as i32, s.place())).collect();
    let taken: Vec<(Tick, u8, i32, String)> = game.named("JungleCampCapture").map(|s| (s.at, s.number("TeamID") as u8, s.number("CampID") as i32, s.text("CampType").to_owned())).collect();
    // the mercenaries a side gets: of its own, born at a camp it took last
    let mut whose: HashMap<u32, usize> = HashMap::new();
    for u in game.units.iter().filter(|u| matches!(u.player, 11 | 12) && rec.source.catalog.units.get(&u.kind).is_some_and(|k| k.has("Merc"))) {
        let from = taken.iter().enumerate().filter(|(_, t)| t.1 == u.player - 10 && t.0 <= u.at + 1).min_by(|a, b| {
            let d = |t: &(Tick, u8, i32, String)| places.get(&t.2).map_or(f32::MAX, |p| far(*p, u.place));
            d(a.1).total_cmp(&d(b.1)).then(b.1.0.cmp(&a.1.0))
        });
        if let Some((k, _)) = from { whose.insert(u.tag, k); }
    }
    let structures: HashSet<u32> = rec.structures.iter().map(|s| s.tag).collect();
    let mut dealt = vec![0.0f64; taken.len()];
    for d in rec.damage.iter().filter(|d| structures.contains(&d.victim)) { if let Some(k) = whose.get(&d.source) { dealt[*k] += d.amount as f64 } }
    let mut leads: [Vec<f64>; 2] = Default::default();
    for (k, (at, team, _, kind)) in taken.iter().enumerate() {
        let next = c.objectives.iter().find(|o| o.0 > *at).map(|o| seconds(o.0 - at));
        if let Some(n) = next { leads[*team as usize - 1].push(n) }
        out.moments.push(Moment { id: "camp".into(), module: M, at: *at, until: *at, team: *team, place: places.get(&taken[k].2).copied(), title: format!("Взят лагерь: {}", camp(kind)), weight: dealt[k], players: Vec::new(),
            detail: format!("Урон наёмников по строениям: {:.0}.{}", dealt[k], next.map_or(String::new(), |n| format!(" До события карты {:.0} с.", n))), values: [("structure_damage".to_owned(), round(dealt[k]))].into_iter().chain(next.map(|n| ("before_objective_s".to_owned(), round(n)))).collect() });
    }
    out.teams(M, Outline { id: "camps", title: "Взято лагерей", about: "Лагеря наёмников, взятые за матч.", unit: Unit::Count, better: Better::More, main: true }, |t| Some(taken.iter().filter(|k| k.1 == t + 1).count() as f64));
    out.teams(M, Outline { id: "camp_damage", title: "Урон лагерей по строениям", about: "Сколько урона строениям врага нанесли наёмники взятых лагерей.", unit: Unit::Points, better: Better::More, main: false }, |t| Some(taken.iter().zip(&dealt).filter(|k| k.0.1 == t + 1).map(|k| k.1).sum()));
    out.teams(M, Outline { id: "camp_lead", title: "Лагерь до события карты", about: "Обычное (медианное) время от захвата лагеря до ближайшего события карты.", unit: Unit::Seconds, better: Better::Neither, main: false }, |t| median(&leads[t as usize]));
}
fn camp(kind: &str) -> String { match kind { "Siege Camp" => "осадный".into(), "Bruiser Camp" => "силовой".into(), "Boss Camp" => "босс".into(), "Support Camp" => "поддержки".into(), "Doubloons Camp" => "дублоны".into(), other => other.to_lowercase() } }

/// Everything a hero does that is worth something leaves a mark at a loop; a loop without one in the window around it gave nothing.
fn idle(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let mut marks: Vec<Vec<Tick>> = vec![Vec::new(); 10];
    for d in rec.damage.iter().filter(|d| d.amount + d.absorbed > 0.0) {
        for p in [d.player, d.victim_player].into_iter().filter_map(index) { marks[p].push(d.tick) }
        // the experience of a kill nearby
        if d.killed && d.xp > 0.0 { if let Some(team) = rec.team(d.victim_player) { for p in rec.of_team(1 - team) { let h = rec.hero(p, d.tick); if h.alive && far(h.at, d.place) <= c.sight(p) { marks[p as usize - 1].push(d.tick) } } } }
    }
    for h in rec.heals.iter().filter(|h| h.amount > 0.0) { if let Some(p) = index(h.player) { marks[p].push(h.tick) } }
    for g in c.globes.iter().filter_map(|g| g.taken) { marks[g.1 as usize - 1].push(g.0) }
    for (t, p) in &rec.fountains { marks[*p as usize - 1].push(*t) }
    // it sees an enemy its side would not see from elsewhere
    for t in (c.rec.gates()..rec.end()).step_by(SECOND as usize) {
        for p in 1..=10u8 {
            let h = rec.hero(p, t);
            if h.alive && (1..=10u8).any(|e| { let v = rec.hero(e, t); rec.team(e) != rec.team(p) && v.alive && v.seen && far(v.at, h.at) <= c.sight(p) }) { marks[p as usize - 1].push(t) }
        }
    }
    let half = ticks(c.set.idle_window) / 2;
    let mut shares = [None; 10];
    for (k, marks) in marks.iter_mut().enumerate() {
        marks.sort_unstable();
        let (mut living, mut empty, mut i, mut run) = (0u32, 0u32, 0, None::<Tick>);
        for t in rec.gates()..rec.end() {
            while i < marks.len() && marks[i] + half < t { i += 1 }
            let nothing = marks.get(i).is_none_or(|m| *m > t + half);
            let h = &rec.at(t)[k];
            if h.alive { living += 1; empty += nothing as u32 }
            match (h.alive && nothing, run) {
                (true, None) => run = Some(t),
                (false, Some(from)) => {
                    if t - from >= ticks(30.0) { out.moments.push(Moment { id: "dead_time".into(), module: M, at: from, until: t, team: rec.team(k as u8 + 1).unwrap_or(0) + 1, players: vec![k as u8 + 1], place: Some(rec.at(from)[k].at), title: "Долго без пользы".into(), detail: format!("{:.0} с без опыта, урона, лечения и разведки.", seconds(t - from)), weight: seconds(t - from), values: [("seconds".to_owned(), round(seconds(t - from)))].into() }) }
                    run = None;
                }
                _ => {}
            }
        }
        shares[k] = percent(empty as f64, living as f64);
    }
    out.players(M, Outline { id: "dead_time", title: "Мёртвое время", about: "Доля времени живого героя, когда рядом с этой секундой он не получил опыта, не нанёс и не получил урона, никого не лечил и не видел врага. Дорога тоже входит.", unit: Unit::Percent, better: Better::Less, main: true }, |p| shares[p as usize - 1]);
}
fn waves(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let mut held = [[0.0f64; 2]; 2]; // side: seconds the wave stood on the other's half, all
    for (lane, l) in rec.lanes.iter().enumerate() {
        let fronts: Vec<_> = rec.fronts.iter().filter(|f| f.lane == lane && f.at >= rec.gates()).collect();
        if fronts.is_empty() { continue }
        for f in &fronts { for t in 0..2 { held[t][1] += 1.0; held[t][0] += ((f.share > 0.5) == (t == 0)) as u8 as f64 } }
        let by: BTreeMap<Tick, f32> = fronts.iter().map(|f| (f.at / SECOND, f.share)).collect();
        let (first, mut last) = (*by.keys().next().unwrap_or(&0), 0.5);
        let values = (first..=rec.end() / SECOND).map(|s| { last = by.get(&s).copied().unwrap_or(last); (last * 1000.0).round() / 1000.0 }).collect();
        out.series.push(Series { id: format!("wave_{}", l.number), module: M, title: l.name.clone(), unit: Unit::Count, every: SECOND, first: first * SECOND, values });
        for f in crate::land::freezes(c).into_iter().filter(|f| f.lane as usize == lane) {
            let (long, lost) = (seconds(f.until - f.from), f.lost as f64);
            out.moments.push(Moment { id: "freeze".into(), module: M, at: f.from, until: f.until, team: f.team, players: Vec::new(), place: Some(f.place), title: format!("Волна стоит у башен: {}", l.name.to_lowercase()), detail: format!("{long:.0} с у своих строений; враг не собрал {lost:.0} опыта."), weight: lost, values: [("seconds".to_owned(), round(long)), ("enemy_xp_lost".to_owned(), round(lost))].into() });
        }
    }
    out.teams(M, Outline { id: "wave_forward", title: "Волны на чужой половине", about: "Доля времени, когда крипы встречались на половине линии, принадлежащей врагу.", unit: Unit::Percent, better: Better::More, main: false }, |t| percent(held[t as usize][0], held[t as usize][1]));
}
