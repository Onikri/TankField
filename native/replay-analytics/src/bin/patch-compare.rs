//! patch-compare [--old 98785] [--new 98858] [--heroes changed|all|Имя,Имя] [--against Muradin] [--level 20] [--duels 3] [--numbers] [--out FILE]
//! Two versions of the game side by side, each in a process of its own: nothing is started twice. First the numbers of the balance as each engine
//! has them, then the same trials in both: every button on a target that stands, ten seconds of attacks, duels of the engine's own players with the
//! same seeds. The engine is exact, so where the balance is the same the outcome is the same to the last bit: what differs is the patch's doing.
//! A duel says who wins with such an AI, not with people.
use replay_analytics::{lab::*, patches::*, source::Result};
use std::collections::BTreeSet;
use std::time::Instant;

fn go(args: &[String]) -> Result<()> {
    let begun = Instant::now();
    let or = Asked::default();
    let asked = Asked {
        old: number(args, "--old", or.old)?, new: number(args, "--new", or.new)?, heroes: option(args, "--heroes").unwrap_or(or.heroes), against: option(args, "--against").unwrap_or(or.against),
        level: number(args, "--level", or.level)?, duels: number(args, "--duels", or.duels)?, only_numbers: args.iter().any(|a| a == "--numbers"),
    };
    let all = compare(&asked, &|k, many, hero| if k > 0 { eprintln!("{k}/{many} {hero}") } else { eprintln!("обе версии открыты за {:.0} с", begun.elapsed().as_secs_f32()) })?;
    let Compared { old, new, changed, lone, heroes, trials: pairs, failed, .. } = &all;
    println!("{old} → {new}: чисел баланса {} и {}, отличается {}", all.numbers[0], all.numbers[1], changed.len());
    let told: Vec<&Changed> = changed.iter().filter(|c| c.both).collect();
    println!("Изменённые числа: {}", if told.is_empty() { "нет" } else { "" });
    for c in told { println!("  {}: {} {} {}: {} → {}{}", c.hero, c.family, c.entry, c.field, if c.old.is_empty() { "нет" } else { &c.old }, if c.new.is_empty() { "нет" } else { &c.new }, c.percent.map_or(String::new(), |p| format!(" ({p:+.1} %)"))) }
    println!("Новые и убранные записи: {}", lone.len());
    for l in lone { println!("  {l}") }

    if !asked.only_numbers {
        let differ: Vec<&Pair> = pairs.iter().filter(|p| !p.same).collect();
        println!("Опыты: героев {}, пар {}, исход разный в {}", heroes.len() - failed.len(), pairs.len(), differ.len());
        let line = |name: &str, x: f64, y: f64| if x == y { String::new() } else { format!(", {name} {x:.0} → {y:.0}{}", percent(x, y).map_or(String::new(), |p| format!(" ({p:+.1} %)"))) };
        let pressed = |effect: &str| all.pressed.contains(effect);
        for p in differ.iter().filter(|p| !p.trial.starts_with("Duel")) { println!("  {} {}{}{}{}", p.hero, p.trial, line("урон", p.old.damage, p.new.damage), line("лечение", p.old.healing, p.new.healing), if p.old.control == p.new.control { String::new() } else { format!(", контроль {:.2} → {:.2} с", p.old.control, p.new.control) });
            // the sum has the weapon in it too: what it is made of says how much the button itself changed
            for effect in p.old.by.keys().chain(p.new.by.keys()).collect::<BTreeSet<_>>() { let of = |o: &Outcome| o.by.get(effect).copied().unwrap_or(0.0); let l = line(effect, of(&p.old), of(&p.new)); if !l.is_empty() { println!("    {}", &l[2..]) } }
        }
        for hero in heroes {
            let own: Vec<&&Pair> = differ.iter().filter(|p| p.hero == *hero && p.trial.starts_with("Duel")).collect();
            if own.is_empty() { continue }
            let own_all = pairs.iter().filter(|p| p.hero == *hero && p.trial.starts_with("Duel"));
            let (n, x, y, w, v) = own_all.fold((0.0, 0.0, 0.0, 0, 0), |s, p| (s.0 + 1.0, s.1 + p.old.damage, s.2 + p.new.damage, s.3 + p.old.kills.is_some() as u32, s.4 + p.new.kills.is_some() as u32));
            println!("  {hero} дуэли с ИИ ({n:.0}){}, побед {w} → {v}", line("урон за дуэль", x / n, y / n));
            // the game's own AI does not play every hero: what it does not press proves nothing about the patch
            let idle = pairs.iter().filter(|p| p.hero == *hero && p.trial.starts_with("Duel") && !p.old.by.keys().chain(p.new.by.keys()).any(|e| pressed(e))).count();
            if idle > 0 { println!("    в {idle} из {n:.0} дуэлей ИИ игры не нажал этим героем ни одной способности: по ним о патче судить нельзя") }
        }
        for e in failed { println!("  не удалось: {e}") }
    }
    println!("за {:.0} с", begun.elapsed().as_secs_f32());
    if let Some(out) = option(args, "--out") { std::fs::write(&out, serde_json::to_vec_pretty(&all).map_err(|e| e.to_string())?).map_err(|e| format!("{out}: {e}"))? }
    Ok(())
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") { eprintln!("patch-compare [--old 98785] [--new 98858] [--heroes changed|all|Имя,Имя] [--against Muradin] [--level 20] [--duels 3] [--numbers] [--out ФАЙЛ]"); return }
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
