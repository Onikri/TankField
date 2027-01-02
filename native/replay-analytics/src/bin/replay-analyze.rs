//! replay-analyze FILE [--out report.json] [--tables] [--only macro,fights] : the report of a match. FILE is a replay (.StormReplay: the engine
//!   computes it once, minutes, without picture or sound; the streams stay in .codex-local/replay-analytics) or a computed stream (.hsim).
//!   --map "Cursed Hollow" : the stream is of a match nobody recorded (the computer played it), on that map.
//! replay-analyze zones FILE --at 5:30 : where every ability that can be used reaches at that time.
//! replay-analyze holo FILE [--out FILE] : the fights in words; the file is what the client shows over the match.
//! replay-analyze rounds FILE --at LOOP --ai 1,2,6,7 : the fight from there again and again, those heroes led by the AI.
//! replay-analyze bench FILE : the pass over the match alone, with NoopSink, and with the analysis.
//! replay-analyze score FILE : the game's own score of the match, to compare with.
//! replay-analyze scout REPORT.json ... : what the reports of several matches say of each hero together.
//! replay-analyze train FOLDER : fits the chance to win to the replays there; prints the model.
use replay_analytics::{model::*, recording::Recording, report::*, source::*, telemetry::*, *};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn option(args: &[String], name: &str) -> Option<String> { args.iter().position(|a| a == name).and_then(|k| args.get(k + 1)).cloned() }
fn root() -> Result<PathBuf> {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    starts.iter().flatten().flat_map(|s| s.ancestors()).find(|f| f.join(".codex-local/port/boot_image.bin").exists()).map(Path::to_path_buf).ok_or("не найдена папка проекта с движком (.codex-local/port)".into())
}
fn replays(folder: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(folder).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { replays(&p, out) } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("stormreplay")) { out.push(p) } } }
/// The streams of a match; a replay the engine has not computed yet is computed now.
fn files(path: &Path, args: &[String]) -> Result<Files> {
    if path.extension().is_some_and(|e| e == "hsim") {
        let name = path.file_stem().unwrap_or_default().to_owned();
        let replay = option(args, "--replay").map(PathBuf::from).or_else(|| { let mut all = Vec::new(); replays(&Path::new(&std::env::var_os("USERPROFILE")?).join("Documents/Heroes of the Storm/Accounts"), &mut all); all.into_iter().find(|p| p.file_stem() == Some(&name)) }).ok_or("реплей этого потока не найден: добавьте --replay ФАЙЛ")?;
        return Ok(Files { stream: path.to_path_buf(), replay });
    }
    let root = root()?;
    let folder = root.join(".codex-local/replay-analytics");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let name = path.file_stem().ok_or("у реплея нет имени")?.to_string_lossy().into_owned();
    let files = Files { stream: folder.join(format!("{name}.hsim")), replay: path.to_path_buf() };
    if files.whole() { return Ok(files) }
    // the player built with the record of fights stands beside the usual one, which may be older than it
    let own = ["play_lab.exe", "play_analytics.exe"].map(|p| root.join(".codex-local/port").join(p)).into_iter().find(|p| p.exists()).unwrap_or_default();
    let player = std::env::var_os("REPLAY_PLAYER").map_or_else(|| if own.exists() { own } else { root.join(".codex-local/port/play.exe") }, PathBuf::from);
    eprintln!("движок считает матч (несколько минут, один раз) ...");
    let begun = Instant::now();
    // whole under its own name only when it is whole
    let making = folder.join(format!("{name}.making.hsim"));
    let play = |bare: &str| std::process::Command::new(&player).arg(root.join(".codex-local/port/boot_image")).arg(&making).arg("--open").arg(std::path::absolute(path).map_err(|e| e.to_string())?)
        .current_dir(&root).env("PLAY_COMBAT", "1").env("PLAY_BARE", bare).stdin(std::process::Stdio::null()).output().map_err(|e| format!("{}: {e}", player.display()));
    // the match without its picture; one that does not go that way, with it
    let mut run = play("1")?;
    if !run.status.success() { run = play("")? }
    let end = |f: &Path, e: &str| { let mut p = f.to_path_buf().into_os_string(); p.push(e); PathBuf::from(p) };
    let _ = std::fs::remove_file(end(&making, ".show"));
    if !run.status.success() { return Err(format!("движок остановился: {}", String::from_utf8_lossy(&run.stdout).lines().find(|l| l.starts_with("stopped")).unwrap_or("причина не названа"))) }
    if !end(&making, ".catalog.json").exists() { return Err("этот плеер собран без записи боёв: пересоберите play.exe".into()) }
    for e in [".facts", ".combat", ".catalog.json", ".types.json", ""] { std::fs::rename(end(&making, e), end(&files.stream, e)).map_err(|x| x.to_string())? }
    eprintln!("посчитан за {:.0} с", begun.elapsed().as_secs_f32());
    Ok(files)
}
fn report(args: &[String]) -> Result<()> {
    let path = PathBuf::from(&args[0]);
    // a match the computer's heroes played has no replay, only its map
    let source = match option(args, "--map") { Some(map) => lived::without_replay(path.clone(), &map)?, None => Source::open(files(&path, args)?)? };
    let begun = Instant::now();
    let mut pipeline = AnalyticsPipeline::new(&source);
    if let Some(only) = option(args, "--only") {
        pipeline.modules = only.split(',').map(|m| serde_json::from_value(serde_json::json!(m)).map_err(|_| format!("нет модуля «{m}»"))).collect::<Result<_>>()?;
    }
    let last = drive(&source, &mut pipeline, None)?;
    let (report, rec) = pipeline.finish();
    let out = option(args, "--out").map_or_else(|| path.with_extension("report.json"), PathBuf::from);
    std::fs::write(&out, serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", out.display()))?;
    if args.iter().any(|a| a == "--tables") { export(&rec, &report, &out).map_err(|e| e.to_string())? }
    eprintln!("{} тактов, {} показателей, {} моментов, {:.1} с: {}", last, report.metrics.len(), report.moments.len(), begun.elapsed().as_secs_f32(), out.display());
    Ok(())
}
fn at(source: &Source, time: &str) -> Result<Tick> {
    let (m, s) = time.split_once(':').ok_or("время: МИН:СЕК")?;
    Ok(source.game.gates + 16 * (60 * m.parse::<u32>().map_err(|e| e.to_string())? + s.parse::<u32>().map_err(|e| e.to_string())?))
}
fn threat(args: &[String]) -> Result<()> {
    let source = Source::open(files(Path::new(&args[0]), args)?)?;
    let tick = at(&source, &option(args, "--at").ok_or("когда: --at МИН:СЕК")?)?;
    let mut rec = Recording::new(&source);
    drive(&source, &mut rec, None)?;
    println!("{}", serde_json::to_string_pretty(&zones(&rec, tick)).map_err(|e| e.to_string())?);
    Ok(())
}
fn hologram(args: &[String]) -> Result<()> {
    let source = Source::open(files(Path::new(&args[0]), args)?)?;
    let mut pipeline = AnalyticsPipeline::new(&source);
    drive(&source, &mut pipeline, None)?;
    let (report, rec) = pipeline.finish();
    let begun = Instant::now();
    let all = holo::holo(&rec, Settings::default());
    println!("{}{:.2} s", holo::told(&all, &report), begun.elapsed().as_secs_f32());
    if let Some(out) = option(args, "--out") { std::fs::write(out, serde_json::to_vec(&all).map_err(|e| e.to_string())?).map_err(|e| e.to_string())? }
    Ok(())
}
fn bench(args: &[String]) -> Result<()> {
    let source = Source::open(files(Path::new(&args[0]), args)?)?;
    let time = |f: &mut dyn FnMut() -> Result<Tick>| -> Result<f32> { let mut best = f32::MAX; for _ in 0..3 { let t = Instant::now(); f()?; best = best.min(t.elapsed().as_secs_f32()) } Ok(best) };
    let noop = time(&mut || drive(&source, &mut NoopSink, None))?;
    let whole = time(&mut || { let mut p = AnalyticsPipeline::new(&source); let n = drive(&source, &mut p, None)?; std::hint::black_box(p.finish().0); Ok(n) })?;
    let light = time(&mut || { let mut p = AnalyticsPipeline::new(&source); p.modules.retain(|m| *m != Module::Space); let n = drive(&source, &mut p, None)?; std::hint::black_box(p.finish().0); Ok(n) })?;
    println!("проход с NoopSink {noop:.2} с; анализ без позиций {light:.2} с; весь анализ {whole:.2} с");
    Ok(())
}
fn scout(args: &[String]) -> Result<()> {
    let mut all = BTreeMap::<(String, String), (String, Vec<f64>)>::new();
    let mut n = BTreeMap::<String, u32>::new();
    for path in args {
        let r: Report = serde_json::from_slice(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?).map_err(|e| format!("{path}: {e}"))?;
        for p in &r.players { *n.entry(p.hero.clone()).or_default() += 1 }
        for m in r.metrics.iter().filter(|m| !m.players.is_empty()) { for p in &r.players { if let Some(v) = m.players.get(p.place as usize - 1).copied().flatten() { all.entry((p.hero.clone(), m.id.clone())).or_insert_with(|| (m.title.clone(), Vec::new())).1.push(v) } } }
    }
    let mut out = BTreeMap::<String, serde_json::Value>::new();
    for ((hero, id), (title, v)) in all { let e = out.entry(hero.clone()).or_insert_with(|| serde_json::json!({ "matches": n[&hero], "metrics": {} })); e["metrics"][id] = serde_json::json!({ "title": title, "median": median(&v).map(round), "of": v.len() }) }
    println!("{}", serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?);
    Ok(())
}
/// A logistic curve through the features at every minute of every match (when the replay tells both sides' experience); five parts, each once
/// left out to be foretold.
fn train(args: &[String]) -> Result<()> {
    let (schema, mut paths) = (schema()?, Vec::new());
    replays(Path::new(&args[0]), &mut paths);
    paths.sort();
    let (mut seen, mut matches, mut names) = (HashSet::new(), Vec::<Vec<([f64; FEATURES], f64)>>::new(), BTreeMap::<String, u32>::new());
    let games = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..8 { s.spawn(|| while let Some((k, p)) = { let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); paths.get(k).map(|p| (k, p)) } { if let Ok(g) = Game::read(p, &schema) { games.lock().unwrap().push((k, g)) } }); });
    let mut games = games.into_inner().unwrap();
    games.sort_by_key(|g| g.0);
    for (_, g) in &games {
        // one match may lie there twice: of two accounts
        if !seen.insert((g.map.clone(), g.end, g.gates, g.units.len())) || g.heroes.len() != 10 || g.named("TownStructureInit").count() < 4 || g.over < g.gates + 960 * 5 { continue }
        for s in &g.stats { if !is_common(&s.name) { *names.entry(format!("{}: {}", g.map, s.name)).or_default() += 1 } }
        let Some(winner) = g.winner else { continue };
        let story = Story::of(g);
        matches.push(story.told().filter(|t| t + 160 < g.over).map(|t| (story.features(t, None), (winner == 0) as u8 as f64)).collect());
    }
    if args.iter().any(|a| a == "--events") { for (k, v) in names { eprintln!("{v:5} {k}") } }
    let fit = |of: &dyn Fn(usize) -> bool| -> Vec<f64> {
        let mut w = vec![0.0; FEATURES];
        for _ in 0..30 {
            let (mut g, mut h) = (vec![0.0; FEATURES], vec![vec![0.0; FEATURES]; FEATURES]);
            for (_, m) in matches.iter().enumerate().filter(|m| of(m.0)) { for (f, y) in m {
                let p = 1.0 / (1.0 + (-f.iter().zip(&w).map(|(a, b)| a * b).sum::<f64>()).exp());
                // a match counts once, however long it was
                let n = 1.0 / m.len() as f64;
                for i in 0..FEATURES { g[i] += n * (y - p) * f[i]; for j in 0..FEATURES { h[i][j] += n * p * (1.0 - p) * f[i] * f[j] } }
            } }
            for i in 0..FEATURES { g[i] -= 0.1 * w[i]; h[i][i] += 0.1 }
            // Newton's step by elimination
            for i in 0..FEATURES { let d = h[i][i]; for j in i..FEATURES { h[i][j] /= d } g[i] /= d; for k in 0..FEATURES { if k != i { let q = h[k][i]; for j in i..FEATURES { let v = h[i][j]; h[k][j] -= q * v } g[k] -= q * g[i] } } }
            for i in 0..FEATURES { w[i] += g[i] }
        }
        w
    };
    let (mut right, mut brier, mut n) = (0.0, 0.0, 0.0);
    for part in 0..5 {
        let m = Model { weights: fit(&|k| k % 5 != part), ..Model::default() };
        for (_, x) in matches.iter().enumerate().filter(|x| x.0 % 5 == part) { for (f, y) in x { let p = m.chance(f); let e = 1.0 / x.len() as f64; right += e * ((p > 0.5) == (*y > 0.5)) as u8 as f64; brier += e * (p - y).powi(2); n += e } }
    }
    let model = Model { matches: matches.len(), weights: fit(&|_| true), right: right / n, brier: brier / n };
    println!("{}", serde_json::to_string(&model).map_err(|e| e.to_string())?);
    Ok(())
}
/// rounds FILE --at LOOP [--seconds 20] [--rounds 5] [--ai 1,2,3] [--away 4,5] [--difficulty 13] : a fight again and again, led by the AI.
fn rounds(args: &[String]) -> Result<()> {
    let list = |name: &str| option(args, name).unwrap_or_default().split(',').filter_map(|p| p.parse::<u8>().ok()).collect::<Vec<_>>();
    let (ai, away) = (list("--ai"), list("--away"));
    let part = |p: u8| if ai.contains(&p) { rounds::Part::Ai } else if away.contains(&p) { rounds::Part::Away } else { rounds::Part::Record };
    let number = |name: &str, or: u32| lab::number(args, name, or);
    let asked = rounds::Asked { at: number("--at", 0)?, seconds: number("--seconds", 20)?, rounds: number("--rounds", 5)?, difficulty: number("--difficulty", 13)? as u8, parts: (1..=10).map(part).collect(), image: lab::image_of(number("--build", 98785)?) };
    let begun = Instant::now();
    let told = rounds::play(Path::new(&args[0]), &asked, &mut |k, many, _| eprintln!("{k} из {many}, {:.1} с", begun.elapsed().as_secs_f32()))?;
    let line = |name: String, r: &rounds::Round| println!("{name}: погибло {}:{}, жизнь {:.2}:{:.2}, урон {:.0}:{:.0}", r.dead(0), r.dead(1), r.life(0), r.life(1), r.dealt(0), r.dealt(1));
    if let Some(r) = &told.recorded { line("как в матче".into(), r) }
    for (k, r) in told.rounds.iter().enumerate() { line(format!("бой {}", k + 1), r) }
    Ok(())
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        None | Some("--help") => { println!("replay-analyze РЕПЛЕЙ [--out отчёт.json] [--tables] [--only macro,vision,fights,mechanics,space,tempo,mind,verdict]\nreplay-analyze zones|bench|scout|train ..."); Ok(()) }
        Some("zones") if args.len() > 1 => threat(&args[1..]),
        Some("holo") if args.len() > 1 => hologram(&args[1..]),
        Some("rounds") if args.len() > 1 => rounds(&args[1..]),
        Some("bench") if args.len() > 1 => bench(&args[1..]),
        Some("score") if args.len() > 1 => files(Path::new(&args[1]), &args[1..]).and_then(|f| Ok(println!("{}", serde_json::to_string(&Game::read(&f.replay, &schema()?)?.scores).map_err(|e| e.to_string())?))),
        Some("scout") => scout(&args[1..]),
        Some("train") if args.len() > 1 => train(&args[1..]),
        Some(_) => report(&args),
    };
    if let Err(e) = done { eprintln!("replay-analyze: {e}"); std::process::exit(1) }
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
