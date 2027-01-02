//! A. Experience left on the ground, camps against the events of the map, time that gave nothing, where the waves stand.
use crate::context::*;
use crate::recording::index;
use crate::report::*;
use crate::telemetry::*;
use std::collections::{BTreeMap, HashMap, HashSet};

const M: Module = Module::Macro;

pub fn tell(c: &Context, out: &mut Report) {
    objective_buildings(c,out);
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
fn objective_rates(
    out: &mut Report,
    total: [f64; 2],
    counts: [usize; 2],
    labels: (&'static str, &'static str),
) {
    if counts == [0, 0] {
        return;
    }
    out.teams(M, Outline {
        id:"objective_uses", title:labels.0,
        about:"Одна активация на нескольких линиях считается один раз. На Браксисе и в Копях учитываются обе стороны.",
        unit:Unit::Count,better:Better::More,main:true
    },|t|Some(counts[t as usize] as f64));
    out.teams(M, Outline {
        id:"objective_average", title:labels.1,
        about:"Итог команды за матч, делённый на число активаций. Включены активации без урона. Прочерк означает, что объект не использовали.",
        unit:Unit::Count,better:Better::More,main:true
    },|t| {let i=t as usize; (counts[i]>0).then(||total[i]/counts[i] as f64)});
}

fn activations(
    game: &crate::source::Game,
    deliveries: &[HashSet<u32>; 2],
) -> ([usize; 2], (&'static str, &'static str)) {
    let mut counts = [0usize; 2];
    let mut labels = ("Захваты объекта", "Средний урон за захват");
    for s in &game.stats {
        let field = match s.name.as_str() {
            "SkyTempleCaptured"
            | "GhostShipCaptured"
            | "SoulEatersSpawned"
            | "DragonKnightActivated" => "TeamID",
            "RavenCurseActivated" => {
                labels = ("Проклятия", "Средний урон за проклятие");
                "TeamID"
            }
            "Immortal Defeated" | "Infernal Shrine Captured" => "Winning Team",
            "VolskayaCapturePointComplete" => "WinningTeam",
            "HauntedMinesGolemsSpawned" => {
                labels = ("Призвано големов", "Средний урон за голема");
                "TeamID"
            }
            "WarheadJunctionNukeFired" => {
                labels = ("Ядерные удары", "Средний урон за запуск");
                "OwningTeam"
            }
            "BraxisHoldoutMapEventComplete" => {
                labels = ("Волны зергов", "Средний урон за волну");
                counts[0] += 1;
                counts[1] += 1;
                continue;
            }
            _ => continue,
        };
        // A temple going neutral also emits SkyTempleCaptured (TeamID 0).
        if let side @ 1..=2 = s.number(field) as usize {
            counts[side - 1] += 1;
        }
    }
    if counts == [0, 0] {
        let mut waves = [HashSet::new(), HashSet::new()];
        for u in &game.units {
            if matches!(
                u.kind.as_str(),
                "AllianceCavalry" | "HordeCavalry" | "GardenTerror"
            ) && matches!(u.player, 11 | 12)
            {
                waves[(u.player - 11) as usize].insert(u.at);
            }
        }
        counts = waves.each_ref().map(HashSet::len);
    }
    if deliveries.iter().any(|d| !d.is_empty()) {
        counts = deliveries.each_ref().map(HashSet::len);
        labels = ("Доставлено грузов", "Средний урон за доставку");
    }
    (counts, labels)
}

// Damage actually applied to buildings. A temple's weapon can have a neutral
// owner. Credit it to the opposing side of the struck building.
fn objective_buildings(c: &Context, out: &mut Report) {
    let rec = c.rec;
    let game = &rec.source.game;
    if game.named("Altar Captured").next().is_some() {
        let mut shots = [0.; 2];
        let mut altars = [0; 2];
        for s in game.named("Altar Captured") {
            if let side @ 1..=2 = s.number("Firing Team") as usize {
                altars[side - 1] += 1;
                shots[side - 1] += 1. + s.number("Towns Owned");
            }
        }
        out.teams(M, Outline {
            id: "objective_altar_shots", title: "Выстрелы алтарей по цитадели",
            about: "За захват алтаря один выстрел плюс по одному за каждую колокольню команды. Без босса, сапёров и обстрела за шесть башен.",
            unit: Unit::Count, better: Better::More, main: true,
        }, |t| Some(shots[t as usize]));
        objective_rates(
            out,
            shots,
            altars,
            ("Захвачено алтарей", "Среднее число выстрелов за алтарь"),
        );
        return;
    }
    // Only the pushing form belongs here. Neutral defenders and duel units
    // share several name prefixes with the units that attack buildings.
    const OBJECTIVES: &[(&str, &[&str], &[&str])] = &[
        (
            "Урон бессмертных",
            &["BossDuelLanerHeaven", "BossDuelLanerHell"],
            &[
                "BossDuelLaner",
                "LanerAngelWeapon",
                "LanerDemonWeapon",
                "AngelicExplosionsLaner",
                "AngelicCleaveLaner",
                "DemonicExplosionsLaner",
                "DemonicCleaveLaner",
            ],
        ),
        (
            "Урон карателей",
            &["MercPunisherLaner"],
            &["MercPunisher", "Punisher"],
        ),
        (
            "Урон зергов",
            &[
                "ZergZergling",
                "ZergBaneling",
                "ZergHydralisk",
                "ZergGuardian",
                "ZergUltralisk",
            ],
            &["Zerg"],
        ),
        (
            "Урон кавалерии",
            &["AllianceCavalry", "HordeCavalry"],
            &[
                "AllianceCavalry",
                "HordeCavalry",
                "AllianceSuperCavalry",
                "HordeSuperCavalry",
            ],
        ),
        (
            "Урон ткачей и пауков",
            &["SoulEater", "SoulEaterMinion"],
            &["SoulEater"],
        ),
        (
            "Урон ужасов сада",
            &["GardenTerror", "OvergrowthPlant"],
            &["GardenTerror", "OvergrowthPlant"],
        ),
        (
            "Урон могильных големов",
            &["UnderworldSummonedBoss", "UnderworldSummonedBossBody"],
            &["UnderworldSummonedBoss"],
        ),
        (
            "Урон рыцаря-дракона",
            &["VehicleDragon"],
            &["VehicleDragon", "DragonKnight", "DragonFireBreath"],
        ),
        (
            "Урон «Триглава»",
            &[
                "VolskayaVehicle",
                "VolskayaVehicleGunner",
                "VolskayaVehicleSkyLaserMoverUnit",
            ],
            &["VolskayaVehicle"],
        ),
        (
            "Урон ядерных ударов",
            &[
                "NukeSilo",
                "MapMechanicNukeSilo",
                "NukeTargetMinimapIconUnit",
            ],
            &[
                "NukeOuterImpact",
                "NukeInnerImpact",
                "NukeStructure",
                "NukeCenterImpact",
            ],
        ),
        (
            "Урон обстрела Черносерда",
            &["GhostShipBeacon"],
            &["BattleshipBombard"],
        ),
        (
            "Урон от доставки груза",
            &["Payload_Neutral"],
            &["Payload_Attack"],
        ),
    ];
    let kinds: HashSet<_> = game.units.iter().map(|u| u.kind.as_str()).collect();
    let direct = OBJECTIVES
        .iter()
        .find(|(_, units, _)| units.iter().any(|id| kinds.contains(id)))
        // Tracker names sometimes differ from the engine catalog. Fall back
        // to the weapon recorded by the simulation for this match.
        .or_else(|| {
            OBJECTIVES.iter().find(|(_, _, effects)| {
                rec.effects
                    .iter()
                    .any(|name| effects.iter().any(|prefix| name.starts_with(prefix)))
            })
        });
    let sources: HashSet<_> = game
        .units
        .iter()
        .filter(|u| direct.is_some_and(|(_, units, _)| units.contains(&u.kind.as_str())))
        .map(|u| u.tag)
        .collect();
    let temple = game.named("SkyTempleActivated").next().is_some()
        || game.named("SkyTempleShotsFired").next().is_some();
    let curses: Vec<_> = game
        .named("RavenCurseActivated")
        .filter_map(|s| match s.number("TeamID") as u8 {
            team @ 1..=2 => Some((s.at, team - 1)),
            _ => None,
        })
        .collect();
    if direct.is_none()
        && !temple
        && curses.is_empty()
        && game.named("TributeCollected").next().is_none()
    {
        return;
    }
    let buildings: HashMap<_, _> = rec.structures.iter().map(|u| (u.tag, u.team)).collect();
    let troops: HashSet<_> = game
        .units
        .iter()
        .filter(|u| {
            rec.source
                .catalog
                .units
                .get(&u.kind)
                .is_some_and(|k| k.has("Minion") || k.has("Merc"))
        })
        .map(|u| u.tag)
        .collect();
    let mut identified = false;
    let payloads: Vec<_> = game
        .units
        .iter()
        .filter(|u| u.kind == "Payload_Neutral")
        .map(|u| u.at)
        .collect();
    let mut deliveries = [HashSet::new(), HashSet::new()];
    let mut total = [0.; 2];
    for d in &rec.damage {
        let Some(&victim) = buildings.get(&d.victim) else {
            continue;
        };
        if d.amount <= 0. {
            continue;
        }
        let team = 1 - victim;
        if let Some((_, _, effects)) = direct {
            let effect = rec
                .effects
                .get(d.effect as usize)
                .map(String::as_str)
                .unwrap_or("");
            if !sources.contains(&d.source)
                && !effects.iter().any(|prefix| effect.starts_with(prefix))
            {
                continue;
            }
            if rec.team(d.player).is_some_and(|side| side != team) {
                continue;
            }
            if effect.starts_with("Payload_Attack") {
                // All volleys belong to the same payload until the next spawn.
                if let Some(at) = payloads.iter().copied().filter(|at| *at <= d.tick).max() {
                    deliveries[team as usize].insert(at);
                }
            }
            identified = true;
        } else if temple {
            let Some(name) = rec.effects.get(d.effect as usize) else {
                continue;
            };
            if !name.starts_with("LuxoriaTempleStage") || !name.ends_with("WeaponDamage") {
                continue;
            }
        } else {
            // Projectiles can arrive after their shooter has despawned.
            let troop_hit = rec.effects.get(d.effect as usize).is_some_and(|id| {
                id.strip_suffix("WeaponDamage").is_some_and(|name| {
                    matches!(
                        name,
                        "RangedMinion" | "WizardMinion" | "FootmanMinion" | "CatapultMinion"
                    ) || rec
                        .source
                        .catalog
                        .units
                        .get(name)
                        .is_some_and(|k| k.has("Minion") || k.has("Merc"))
                })
            });
            if rec.team(d.player) != Some(team)
                || !(index(d.player).is_some() || troops.contains(&d.source) || troop_hit)
            {
                continue;
            }
            if !curses
                .iter()
                .any(|&(at, side)| side == team && d.tick >= at && d.tick - at < 70 * SECOND)
            {
                continue;
            }
        }
        total[team as usize] += d.amount as f64;
    }
    let (uses, labels) = activations(game, &deliveries);
    let (title, about) = if let Some((label, _, _)) = direct {
        // Old replays may lack combat telemetry. Do not imply a measured zero.
        if !identified && (uses == [0, 0] || rec.damage.is_empty()) {
            return;
        }
        (*label, "Прямой урон объекта по вражеским постройкам за весь матч. Урон сопровождающих героев, наёмников и обычных волн не входит.")
    } else if temple {
        (
            "Урон храмов по постройкам",
            "Урон выстрелов храмов по зданиям противника. Атаки героев и стражей не входят.",
        )
    } else {
        ("Урон по зданиям за проклятие","Урон героев, войск и наёмников команды, собравшей дары, по вражеским постройкам за 70 секунд после активации. Урон по существам исключён.")
    };
    out.teams(
        M,
        Outline {
            id: "objective_buildings",
            title,
            about,
            unit: Unit::Count,
            better: Better::More,
            main: true,
        },
        |t| Some(total[t as usize]),
    );
    objective_rates(out, total, uses, labels);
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
