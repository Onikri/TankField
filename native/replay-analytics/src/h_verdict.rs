//! H. The whole: the chance to win over the match and the moments that cost the most of it; where the enemy can reach at a loop.
use crate::context::*;
use crate::model::*;
use crate::recording::{Recording, HEROIC};
use crate::report::*;
use crate::telemetry::*;
use serde::{Deserialize, Serialize};

const M: Module = Module::Verdict;

pub fn tell(c: &Context, out: &mut Report) {
    let (rec, game) = (c.rec, &c.rec.source.game);
    let model = Model::own();
    if model.matches == 0 { out.miss(M, "Шанс на победу", "Модель не обучена."); return }
    let story = Story::of(game);
    let first = rec.gates();
    let curve: Vec<f64> = (first..rec.end()).step_by(SECOND as usize).map(|t| model.chance(&story.features(t, Some((rec.xp(0, t) as f64, rec.xp(1, t) as f64))))).collect();
    out.series.push(Series { id: "win_chance".into(), module: M, title: "Шанс на победу первой стороны".into(), unit: Unit::Percent, every: SECOND, first, values: curve.iter().map(|v| (v * 1000.0).round() as f32 / 1000.0).collect() });
    out.settings.insert("win_model_matches".into(), model.matches as f64);
    out.settings.insert("win_model_right_share".into(), round(model.right));
    const WINDOW: usize = 15;
    let towns: Vec<(Tick, u8)> = game.named("TownStructureDeath").filter_map(|e| Some((e.at, game.named("TownStructureInit").find(|i| i.number("TownID") == e.number("TownID"))?.number("Team") as u8 - 1))).collect();
    let deaths: Vec<_> = rec.deaths().collect();
    for team in 0..2u8 {
        let own = |v: f64| if team == 0 { v } else { 1.0 - v };
        let mut falls: Vec<(f64, usize)> = (0..curve.len().saturating_sub(WINDOW)).map(|k| (own(curve[k]) - own(curve[k + WINDOW]), k)).collect();
        falls.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut told: Vec<usize> = Vec::new();
        for (fall, k) in falls {
            if told.len() == 5 || fall < 0.03 { break }
            if told.iter().any(|t| t.abs_diff(k) < 2 * WINDOW) { continue }
            told.push(k);
            let (from, until) = (first + k as u32 * SECOND, first + (k + WINDOW) as u32 * SECOND);
            let dead: Vec<_> = deaths.iter().filter(|d| (from..=until).contains(&d.0) && rec.team(d.1) == Some(team)).collect();
            let lost = towns.iter().filter(|t| (from..=until).contains(&t.0) && t.1 == team).count();
            // where it stood: the largest of that side's buildings that fell with it
            let radius = |kind: &str| rec.source.catalog.units.get(kind).map_or(0.0, |u| u.radius);
            let fort = towns.iter().find(|t| (from..=until).contains(&t.0) && t.1 == team).and_then(|t| rec.structures.iter().filter(|s| s.team == team && s.gone.abs_diff(t.0) <= SECOND).max_by(|a, b| radius(&a.kind).total_cmp(&radius(&b.kind))).map(|s| (t.0, s.place)));
            // what the other modules say of these seconds
            let because: Vec<String> = out.moments.iter().filter(|m| m.team == team + 1 && m.module != M && matches!(m.id.as_str(), "blind_death" | "overstay" | "clump" | "late_ultimate" | "staggered" | "missed_soak") && m.at <= until && m.until + ticks(10.0) >= from).map(|m| m.title.to_lowercase()).fold(Vec::new(), |mut v, t| { if !v.contains(&t) { v.push(t) } v });
            let mut what = Vec::new();
            // what the title says is not said again
            if dead.len() > 1 { what.push(format!("погибли: {}", dead.iter().map(|d| c.name(d.1)).collect::<Vec<_>>().join(", "))) }
            if lost > 1 || lost == 1 && !dead.is_empty() { what.push(if lost == 1 { "потеряно укрепление".to_owned() } else { format!("потеряно укреплений: {lost}") }) }
            // the experience both got in these seconds, and the talent the other side reached
            let got = |t: u8| (rec.xp(t, until.min(rec.end() - 1)) - rec.xp(t, from)) as f64;
            let tier = game.named("LevelUp").filter(|e| (from..=until).contains(&e.at) && rec.team(e.number("PlayerID") as u8) == Some(1 - team)).map(|e| e.number("Level") as u32).find(|l| [4, 7, 10, 13, 16, 20].contains(l) && rec.of_team(team).all(|p| (rec.hero(p, until.min(rec.end() - 1)).level as u32) < *l));
            if let Some(l) = tier.filter(|_| !dead.is_empty() || lost > 0) { what.push(format!("враг взял таланты {l}-го уровня")) }
            if what.is_empty() || got(1 - team) - got(team) >= 500.0 { what.push(format!("опыт за {WINDOW} с: враг {:.0}, свои {:.0}", got(1 - team), got(team))) }
            if !because.is_empty() { what.push(format!("перед этим: {}", because.join(", "))) }
            let title = match (dead.len(), lost) { (0, 0) => tier.map_or("Отстали по опыту".into(), |l| format!("Враг раньше взял {l}-й уровень")), (0, _) => "Потеряно укрепление".into(), (1, _) => format!("Смерть: {}", c.name(dead[0].1)), (n, _) => format!("Погибло героев: {n}") };
            let mut detail = what.join("; ");
            if let Some(first) = detail.chars().next() { detail = first.to_uppercase().collect::<String>() + &detail[first.len_utf8()..] + "." }
            out.moments.push(Moment { id: "mistake".into(), module: M, at: dead.iter().map(|d| d.0).min().or(fort.map(|f| f.0)).unwrap_or(from), until, team: team + 1, players: dead.iter().map(|d| d.1).collect(), place: dead.first().map(|d| d.3).or(fort.map(|f| f.1)), title, detail, weight: round(100.0 * fall), values: [("chance_before".to_owned(), round(100.0 * own(curve[k]))), ("chance_after".to_owned(), round(100.0 * own(curve[k + WINDOW])))].into() });
        }
    }
}

/// Where an enemy's ability that can be used at this loop reaches: from the hero as far as its range, and there a circle of its area.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Zone { pub player: PlayerId, pub team: u8, pub ability: String, pub slot: String, pub at: [f32; 2], pub range: f32, pub radius: f32 }
pub fn zones(rec: &Recording, tick: Tick) -> Vec<Zone> {
    let mut out = Vec::new();
    for ((player, ability), _) in rec.ready.iter() {
        let (h, a) = (rec.hero(*player, tick), &rec.source.catalog.abilities[*ability]);
        if !h.alive || !rec.heroic_ready(*player, *ability, tick) || a.range <= 0.0 && a.radius <= 0.0 || a.range >= 100.0 && a.radius <= 0.0 { continue }
        if a.slot == HEROIC && rec.heroic(*player).is_none_or(|x| x.1 != *ability || x.0 > tick) { continue }
        out.push(Zone { player: *player, team: rec.team(*player).unwrap_or(0) + 1, ability: a.ability.clone(), slot: a.slot.clone(), at: h.at, range: if a.range < 100.0 { a.range } else { 0.0 }, radius: if a.radius < 100.0 { a.radius } else { 0.0 } });
    }
    out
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
