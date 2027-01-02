//! fight-lab REPLAY --from M:SS --to M:SS [--after 45] [--vary FILE | --search talents|levels|life|mana|ready|all --side 1|2] [--seeds 3] [--jobs 2]
//!   [--mode ai|record] [--image NAME] [--out FILE]
//! A fight of a replay played again and again by the engine, each time with something else at its beginning, and what came of it judged as the
//! analysis judges a real one. The engine goes back to the very loop (rewind.rs): cooldowns, buffs and shields are as they were.
//! `--mode ai`: from the change on the engine's own players play all ten; every way is played with the same seeds and compared with the unchanged one
//! of the same seed. `record`: everybody repeats the orders of the replay; true only until the change makes the first difference.
//! FILE has a line for every way: `name = command; command` (the commands of engine/hots-engine/src/play/live.rs; HERO3 stands for the unit of player 3; `vitals` takes points, not shares).
use replay_analytics::i_after::*;
use replay_analytics::context::seconds;
use replay_analytics::lab::*;
use replay_analytics::{lived::lived, model::*, recording::Recording, report::*, source::*, telemetry::*, *};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Instant;

/// One way the fight may begin.
#[derive(Clone, Debug, Default, Serialize)]
struct Way { name: String, does: Vec<String> }
/// What came of it: the numbers that are compared, all of the side that is asked about against the other.
#[derive(Clone, Debug, Default, Serialize)]
struct Outcome { chance: f64, kills: f64, structures: f64, camps: f64, xp: f64, damage: f64, control: f64, #[serde(skip_serializing_if = "Vec::is_empty")] refused: Vec<String>, by: BTreeMap<u8, Own> }
/// Of one hero.
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Own { damage: f64, healing: f64, control: f64, taken: f64, deaths: u32 }

/// Loops in which the change of a way is done.
const DONE: Tick = 8;

fn judge(source: &Source, cut: &Cut, side: u8) -> Result<Outcome> {
    let mut rec = Recording::new(source);
    drive(source, &mut rec, None)?;
    let (from, until) = (cut.from, cut.until.min(rec.end() - 1));
    let c = Context::new(&rec, Settings::default());
    let (story, model, deeds) = (Story::of(&source.game), Model::own(), Deeds::new(&c));
    // what the change itself gave (experience with a level) is not what the fight gave: the count begins when it has been done
    let begins = (from + DONE).min(until);
    let gained = gains(&c, &deeds, begins, until);
    let (a, b) = (side as usize, 1 - side as usize);
    let now = |t| { let v = chance(&c, &model, &story, t); if side == 0 { v } else { 1.0 - v } };
    let mut o = Outcome { chance: 100.0 * (now(until) - now(begins)), ..Outcome::default() };
    let less = |x: f64, y: f64| x - y;
    o.kills = less(gained[a].kills as f64, gained[b].kills as f64);
    o.structures = less(gained[a].structures as f64, gained[b].structures as f64);
    o.camps = less(gained[a].camps.len() as f64, gained[b].camps.len() as f64);
    o.xp = less(gained[a].xp, gained[b].xp);
    let within = |t: Tick| begins < t && t <= until;
    for p in 1..=10u8 { o.by.insert(p, Own::default()); }
    for d in rec.damage.iter().filter(|d| within(d.tick) && d.hero && rec.team(d.player) != rec.team(d.victim_player)) {
        let sum = (d.amount + d.absorbed) as f64;
        if let Some(x) = o.by.get_mut(&d.player) { x.damage += sum }
        if let Some(x) = o.by.get_mut(&d.victim_player) { x.taken += sum }
    }
    for h in rec.heals.iter().filter(|h| within(h.tick) && h.hero && rec.own_heal(h.player, h.effect)) { if let Some(x) = o.by.get_mut(&h.player) { x.healing += h.amount as f64 } }
    for e in rec.control.iter().filter(|e| within(e.start)) { if let Some(x) = o.by.get_mut(&e.source) { x.control += seconds(e.end - e.start) } }
    for d in rec.deaths().filter(|d| within(d.0)) { if let Some(x) = o.by.get_mut(&d.1) { x.deaths += 1 } }
    let sum = |f: &dyn Fn(&Own) -> f64| o.by.iter().map(|(p, x)| if rec.team(*p) == Some(side) { f(x) } else { -f(x) }).sum::<f64>();
    let (damage, control) = (sum(&|x| x.damage), sum(&|x| x.control));
    (o.damage, o.control) = (damage, control);
    Ok(o)
}

/// Ways of one kind for a side: each changes one thing, so what it did is that thing's doing.
fn search(what: &str, only: Option<PlayerId>, side: u8, source: &Source, at: Tick, rec: &Recording) -> Vec<Way> {
    let own: Vec<PlayerId> = rec.of_team(side).filter(|p| rec.hero(*p, at).alive && only.is_none_or(|o| o == *p)).collect();
    let name = |p: PlayerId| source.game.heroes[p as usize - 1].name.clone();
    let all = |label: &str, line: &dyn Fn(PlayerId) -> String| Way { name: label.to_owned(), does: own.iter().map(|p| line(*p)).collect() };
    let mut out = Vec::new();
    let wants = |k: &str| what == "all" || what.split(',').any(|w| w == k);
    if wants("life") {
        out.push(all("все со здоровьем 100 %", &|p| { let h = rec.hero(p, at); format!("vitals HERO{p} {} {}", h.life_max, h.energy) }));
        for p in own.iter().copied().filter(|p| { let h = rec.hero(*p, at); h.life < 0.95 * h.life_max }) { let h = rec.hero(p, at); out.push(Way { name: format!("{}: здоровье 100 % вместо {:.0} %", name(p), 100.0 * h.life / h.life_max), does: vec![format!("vitals HERO{p} {} {}", h.life_max, h.energy)] }) }
    }
    if wants("mana") { for p in own.iter().copied().filter(|p| { let h = rec.hero(*p, at); h.energy_max > 0.0 && h.energy < 0.8 * h.energy_max }) { let h = rec.hero(p, at); out.push(Way { name: format!("{}: полная мана вместо {:.0} %", name(p), 100.0 * h.energy / h.energy_max), does: vec![format!("vitals HERO{p} {} {}", h.life, h.energy_max)] }) } }
    if wants("ready") {
        out.push(all("у всех всё готово", &|p| format!("refresh {p}")));
        for p in &own {
            let waits = rec.ready.iter().any(|((q, a), _)| q == p && source.catalog.abilities[*a].slot != "Trait" && !rec.heroic_ready(*p, *a, at));
            if waits { out.push(Way { name: format!("{}: всё готово", name(*p)), does: vec![format!("refresh {p}")] }) }
        }
    }
    if wants("levels") { let level = own.iter().map(|p| rec.hero(*p, at).level).max().unwrap_or(1) as u32; for up in 1..=3u32 { if level + up <= 30 { out.push(Way { name: format!("на {up} ур. больше ({})", level + up), does: own.first().map(|p| format!("level {p} {}", level + up)).into_iter().collect() }) } } }
    // another talent of every tier that had been chosen by then
    if what.split(',').any(|w| w == "talents") { for p in &own {
        let Some(kind) = source.catalog.heroes.values().find(|h| h.unit == source.game.heroes[*p as usize - 1].unit) else { continue };
        let chosen: Vec<&str> = source.game.named("TalentChosen").filter(|s| s.at <= at && s.number("PlayerID") as u8 == *p).map(|s| s.text("PurchaseName")).collect();
        for (tier, _, had) in kind.talents.iter().filter(|t| chosen.contains(&t.2.as_str())) {
            for (_, button, other) in kind.talents.iter().filter(|t| t.0 == *tier && t.2 != *had) { out.push(Way { name: format!("{}: {other} вместо {had}", name(*p)), does: vec![format!("talent {p} {tier}:{button} 1")] }) }
        }
    } }
    out
}

struct Job { way: usize, seed: u32 }
#[derive(Clone, Debug, Serialize)]
struct Line { name: String, does: Vec<String>, runs: usize, /// the mean of the differences from the unchanged fight of the same seed, and how far that mean may be off
    chance: [f64; 2], kills: [f64; 2], structures: [f64; 2], camps: [f64; 2], xp: [f64; 2], damage: [f64; 2], control: [f64; 2], sure: bool, refused: Vec<String> }

fn compare(name: &Way, own: &[Outcome], plain: Option<&[Outcome]>) -> Line {
    let told = |f: &dyn Fn(&Outcome) -> f64| {
        let d: Vec<f64> = own.iter().enumerate().map(|(k, o)| f(o) - plain.map_or(0.0, |p| f(&p[k]))).collect();
        let (n, m) = (d.len() as f64, mean(&d).unwrap_or(0.0));
        // the mean's own error
        let off = if d.len() > 1 { (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt() } else { 0.0 };
        [round(m), round(off)]
    };
    let chance = told(&|o| o.chance);
    Line { name: name.name.clone(), does: name.does.clone(), runs: own.len(), chance, kills: told(&|o| o.kills), structures: told(&|o| o.structures), camps: told(&|o| o.camps), xp: told(&|o| o.xp), damage: told(&|o| o.damage), control: told(&|o| o.control),
        sure: plain.is_some() && own.len() >= 3 && chance[0].abs() > 2.0 * chance[1], refused: own.iter().flat_map(|o| o.refused.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect() }
}

fn lab(args: &[String]) -> Result<()> {
    let begun = Instant::now();
    let replay = std::path::absolute(&args[0]).map_err(|e| e.to_string())?;
    let game = Game::read(&replay, &schema()?)?;
    let at = |name: &str| -> Result<Tick> { let v = option(args, name).ok_or(format!("нужно {name} МИН:СЕК"))?; let (m, s) = v.split_once(':').ok_or(format!("{name}: МИН:СЕК"))?; Ok(game.gates + 16 * (60 * m.parse::<u32>().map_err(|e| e.to_string())? + s.parse::<u32>().map_err(|e| e.to_string())?)) };
    let (from, to) = (at("--from")?, at("--to")?);
    let until = (to + 16 * number(args, "--after", 45u32)?).min(game.over.saturating_sub(1));
    if until <= from { return Err("конец боя раньше начала".into()) }
    let (side, seeds, jobs) = (number(args, "--side", 1u8)?.clamp(1, 2) - 1, number(args, "--seeds", 3u32)?.max(1), number(args, "--jobs", 2usize)?.clamp(1, 6));
    let ai = option(args, "--mode").is_none_or(|m| m != "record");
    let image = option(args, "--image").unwrap_or("boot_image".into());
    let open = |k: usize| -> Result<(Engine, Source, [u64; 3], Cut)> {
        let mut p = Engine::start(&image, &k.to_string(), &[("PLAY_NUMBERS", "1".into())])?;
        p.say(&format!("open\t{}\t{}", replay.display(), p.stream.display()))?;
        p.wait("LIVE ready", 180)?;
        p.go(from)?;
        let files = p.files(&replay);
        // the fight as it was; when the match goes back after it the player writes what the data says of all that has been met
        p.go(until + 8)?;
        let bytes = ends(&files, stays(from))?;
        let was = tails(&files, from, until, bytes)?;
        p.go(from)?;
        let source = Source::open(files)?;
        Ok((p, source, bytes, was))
    };
    let first = open(0)?;
    eprintln!("движок у начала боя за {:.0} с", begun.elapsed().as_secs_f32());
    // the fight as it was, against what the replay itself says of it
    let as_it_was = judge(&lived(&first.1, first.3.clone(), &(1..=10).collect::<Vec<_>>())?, &first.3, side)?;
    let killed = |team: u8| game.named("PlayerDeath").filter(|s| from + DONE < s.at && s.at <= until && game.heroes.iter().any(|h| h.place == s.number("PlayerID") as u8 && h.team == team)).count() as f64;
    if as_it_was.kills != killed(1 - side) - killed(side) { return Err(format!("повтор боя не сошёлся с реплеем: смертей {} вместо {}", as_it_was.kills, killed(1 - side) - killed(side))) }
    let ways: Vec<Way> = {
        let source = lived(&first.1, first.3.clone(), &(1..=10).collect::<Vec<_>>())?;
        let mut rec = Recording::new(&source);
        drive(&source, &mut rec, Some(from))?;
        let mut all = vec![Way { name: "без изменений".into(), does: Vec::new() }];
        if let Some(file) = option(args, "--vary") {
            for l in std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let (name, does) = l.split_once('=').ok_or(format!("«{l}»: нужно имя = команды"))?;
                all.push(Way { name: name.trim().into(), does: does.split(';').map(|d| d.trim().to_owned()).filter(|d| !d.is_empty()).collect() });
            }
        }
        if let Some(what) = option(args, "--search") { all.extend(search(&what, option(args, "--player").and_then(|p| p.parse().ok()), side, &source, from, &rec)) }
        all
    };
    let tags: Vec<u32> = { let mut rec = Recording::new(&first.1); let source = lived(&first.1, first.3.clone(), &[])?; drive(&source, &mut rec, Some(from))?; (1..=10).map(|p| rec.hero(p, from).tag).collect() };
    let seeds = if ai { seeds } else { 1 };
    // all ways with the first seed, then all with the next: whoever stops it early has something to compare
    let todo: Mutex<std::collections::VecDeque<Job>> = Mutex::new((1..=seeds).flat_map(|seed| (0..ways.len()).map(move |way| Job { way, seed })).collect());
    let total = todo.lock().unwrap().len();
    let done: Mutex<BTreeMap<(usize, u32), Outcome>> = Mutex::new(BTreeMap::new());
    let failed: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let work = |opened: (Engine, Source, [u64; 3], Cut)| -> Result<()> {
        let (mut p, base, bytes, _) = opened;
        std::thread::scope(|scope| -> Result<()> {
            while let Some(job) = { let j = todo.lock().unwrap().pop_front(); j } {
                p.go(from)?;
                p.refused.clear();
                if ai { p.say("recorded 0")?; p.say(&format!("seed {}", job.seed))? }
                for line in &ways[job.way].does { p.say(&(1..=10).rev().fold(line.clone(), |l, k| l.replace(&format!("HERO{k}"), &tags[k - 1].to_string())))? }
                if ai { for k in 1..=10 { p.say(&format!("ai {k} 1 13"))? } }
                p.go(until + 8)?;
                let (cut, refused) = (tails(&base.files, from, until, bytes)?, p.refused.clone());
                let (base, done, failed) = (&base, &done, &failed);
                // judged while the engine goes on with the next one: what is common stays in the files
                scope.spawn(move || {
                    let keeps: Vec<u8> = if ai { Vec::new() } else { (1..=10).collect() };
                    match lived(base, cut.clone(), &keeps).and_then(|s| judge(&s, &cut, side)) {
                        Ok(o) => { let mut d = done.lock().unwrap(); d.insert((job.way, job.seed), Outcome { refused, ..o }); eprintln!("{}/{total}", d.len()) }
                        Err(e) => failed.lock().unwrap().push(e),
                    }
                });
            }
            Ok(())
        })
    };
    std::thread::scope(|s| {
        for k in 1..jobs.min(total) { let (work, failed, open) = (&work, &failed, &open); s.spawn(move || if let Err(e) = open(k).and_then(work) { failed.lock().unwrap().push(e) }); }
        if let Err(e) = work(first) { failed.lock().unwrap().push(e) }
    });
    for e in failed.into_inner().unwrap().iter().collect::<BTreeSet<_>>() { eprintln!("не удалось: {e}") }
    let done = done.into_inner().unwrap();
    // only seeds in which the unchanged fight was played as well
    let of = |way: usize| -> Vec<Outcome> { (1..=seeds).filter(|s| done.contains_key(&(0, *s)) && done.contains_key(&(way, *s))).map(|s| done[&(way, s)].clone()).collect() };
    let same = |way: usize| -> Vec<Outcome> { (1..=seeds).filter(|s| done.contains_key(&(0, *s)) && done.contains_key(&(way, *s))).map(|s| done[&(0, s)].clone()).collect() };
    let plain = compare(&ways[0], &of(0), None);
    let mut lines: Vec<Line> = (1..ways.len()).filter(|w| !of(*w).is_empty()).map(|w| compare(&ways[w], &of(w), Some(&same(w)))).collect();
    lines.sort_by(|a, b| b.chance[0].total_cmp(&a.chance[0]));
    println!("Бой {}-{}, счёт до {}; сторона {}; {}", clock(from, game.gates), clock(to, game.gates), clock(until, game.gates), side + 1, if ai { format!("играет ИИ, зёрен {seeds}") } else { "по записи".into() });
    println!("В реплее: шанс {:+.1} п.п., убийства {:+.0}, строения {:+.0}, лагеря {:+.0}, опыт {:+.0}", as_it_was.chance, as_it_was.kills, as_it_was.structures, as_it_was.camps, as_it_was.xp);
    println!("Без изменений{}: шанс {:+.1} ± {:.1}, убийства {:+.1}, строения {:+.1}, опыт {:+.0}", if ai { " (ИИ)" } else { "" }, plain.chance[0], plain.chance[1], plain.kills[0], plain.structures[0], plain.xp[0]);
    for l in &lines { println!("{:>+6.1} ± {:>4.1} {} {}: убийства {:+.1}, строения {:+.1}, опыт {:+.0}, урон {:+.0}{}", l.chance[0], l.chance[1], if l.sure { "ВИДНО " } else { "неясно" }, l.name, l.kills[0], l.structures[0], l.xp[0], l.damage[0], if l.refused.is_empty() { String::new() } else { format!(" [движок отказал: {}]", l.refused.join("; ")) }) }
    println!("{} прогонов за {:.0} с", done.len(), begun.elapsed().as_secs_f32());
    if let Some(out) = option(args, "--out") {
        let runs: Vec<_> = done.iter().map(|((w, s), o)| serde_json::json!({ "way": ways[*w].name, "seed": s, "outcome": o })).collect();
        let all = serde_json::json!({ "from": from, "to": to, "until": until, "side": side + 1, "ai": ai, "image": image, "as_it_was": as_it_was, "unchanged": plain, "ways": lines, "runs": runs });
        std::fs::write(&out, serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?).map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(())
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() { eprintln!("fight-lab РЕПЛЕЙ --from М:СС --to М:СС [--after 45] [--search life,mana,ready,levels|all] [--search talents] [--player N] [--vary ФАЙЛ] [--side 1|2] [--seeds 3] [--jobs 2] [--mode ai|record] [--out ФАЙЛ]"); std::process::exit(2) }
    if let Err(e) = lab(&args) { eprintln!("ошибка: {e}"); std::process::exit(1) }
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
