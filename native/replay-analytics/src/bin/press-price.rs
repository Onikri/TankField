//! press-price REPLAY [--slots Heroic|all] [--player N] [--at M:SS] [--seconds 8] [--out FILE]
//! What a press was worth: the engine plays the match by its record, goes back to where a button was pressed and plays the same seconds without it.
//! Everybody else does what the replay has of them, so the difference is that press's doing, whatever it does: also a buff, a jump, a shield or a
//! creature, which the record alone cannot judge. When there was a better moment near it, or a moment that was let go by, the same button is
//! pressed there and the outcome compared as well. People would have answered otherwise the longer it lasts: only the first seconds are counted.
//! The unit is a hero's life: +1 is one whole hero more on the own side than without the press.
use replay_analytics::{lab::*, prices::*, report::clock, source::*, telemetry::*};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn go(args: &[String]) -> Result<()> {
    let begun = Instant::now();
    let replay = std::path::absolute(&args[0]).map_err(|e| e.to_string())?;
    let name = replay.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let files = Files { stream: root()?.join(format!(".codex-local/replay-analytics/{name}.hsim")), replay };
    if !files.whole() { return Err("матч ещё не посчитан: сначала replay-analyze".into()) }
    let gates = Source::open(files.clone())?.game.gates;
    let or = Asked::default();
    let asked = Asked {
        slots: option(args, "--slots").unwrap_or(or.slots), seconds: number(args, "--seconds", or.seconds)?, image: option(args, "--image").unwrap_or(or.image),
        player: option(args, "--player").map(|p| p.parse::<u8>().map_err(|_| "--player: номер от 1 до 10")).transpose()?,
        at: option(args, "--at").map(|t| -> Result<u32> { let (m, s) = t.split_once(':').ok_or("--at МИН:СЕК")?; Ok(60 * m.parse::<u32>().map_err(|e| e.to_string())? + s.parse::<u32>().map_err(|e| e.to_string())?) }).transpose()?,
    };
    let long = SECOND * asked.seconds;
    let all = price(files, &asked, &|k, total| if k % 5 == 0 || k == total { eprintln!("{k}/{total}, {:.0} с", begun.elapsed().as_secs_f32()) })?;
    println!("Цена нажатий за {} с после них, в целых героях:", long / SECOND);
    for x in &all {
        let what = |v: f64| if v.abs() < SEEN { "ничего не изменила" } else if v > 0.0 { "помогла" } else { "навредила" };
        let price = x.price.map_or(if x.without.is_some() { "цены нет" } else { "не нажата" }.into(), |v| format!("{v:+.2} {}", what(v)));
        let dead = x.without.map_or(String::new(), |w| { let (a, b) = (x.with.their_dead as i32 - w.their_dead as i32, x.with.own_dead as i32 - w.own_dead as i32); if (a, b) == (0, 0) { String::new() } else { format!("; убийств {a:+}, своих смертей {b:+}") } });
        let better = x.better_at.zip(x.better_price).map_or(String::new(), |(t, v)| format!("; в {} было бы {v:+.2}", clock(t, gates)));
        println!("  {} {} {}: {price}{dead}{better}{}{}", clock(x.at, gates), x.hero, x.ability, if x.why.is_empty() { String::new() } else { format!(" | {}", x.why) }, if x.refused.is_empty() { String::new() } else { format!(" | отказ: {}", x.refused.join("; ")) });
    }
    println!("{} нажатий за {:.0} с", all.len(), begun.elapsed().as_secs_f32());
    if let Some(out) = option(args, "--out").map(PathBuf::from) { std::fs::write(&out, serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", out.display()))? }
    Ok(())
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || !Path::new(&args[0]).exists() { eprintln!("press-price РЕПЛЕЙ [--slots Heroic|all] [--player N] [--at М:СС] [--seconds 8] [--out ФАЙЛ]"); std::process::exit(2) }
    if let Err(e) = go(&args) { eprintln!("ошибка: {e}"); std::process::exit(1) }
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
