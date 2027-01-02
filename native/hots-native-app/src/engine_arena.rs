//! Placements of the sandbox (`Arena` of play/live.rs): how many units were kept and how many stand again, and which do not. The file has a
//! line for every hero and every unit, the engine tells every unit it has made (`Placed`) and everything it could not make (`Refused`).

use crate::engine_view::Engine;
use hots_play::play::live::Command;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

/// Kind of unit (for a hero its name in the data) and player -> how many.
type Count = BTreeMap<(String, u8), i32>;

struct Opening {
    want: Count,
    placed: Vec<(u32, Option<(String, u8)>)>,
    refused: usize,
    /// The loop at which the first unit stood.
    from: Option<u32>,
}
struct Saving {
    file: PathBuf,
    before: Option<SystemTime>,
    stood: Count,
}
#[derive(Default)]
pub struct Arena {
    opening: Option<Opening>,
    saving: Option<Saving>,
    pub said: Option<(String, Instant)>,
    /// Those that were not kept, or that do not stand again.
    left: Vec<String>,
}
impl Arena {
    pub fn placed(&mut self, unit: u32) {
        if let Some(opening) = &mut self.opening {
            opening.placed.push((unit, None));
        }
    }
    pub fn refused(&mut self) {
        if let Some(opening) = &mut self.opening {
            opening.refused += 1;
        }
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"said": self.said.as_ref().map(|said| &said.0), "left": self.left})
    }
}

/// The lines `hero PLAYER NAME ...` and `unit KIND PLAYER ...`.
fn wanted(text: &str) -> Count {
    let mut all = Count::new();
    for line in text.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        let (kind, player) = match words[..] {
            ["hero", player, name, ..] => (name, player),
            ["unit", kind, player, ..] => (kind, player),
            _ => continue,
        };
        *all.entry((kind.to_owned(), player.parse().unwrap_or(0))).or_default() += 1;
    }
    all
}
/// The name a unit has in such a file: a hero goes by its own, not by its unit's.
fn name(engine: &Engine, kind: Option<&String>) -> String {
    engine.tactics.hero_of(kind).or(kind).cloned().unwrap_or_default()
}
/// Those of `all` that are not among `some`.
fn without(all: &Count, some: &Count) -> Vec<String> {
    all.iter().filter_map(|(what, many)| {
        let left = many - some.get(what).copied().unwrap_or(0);
        (left > 0).then(|| format!("{} (игрок {}) ×{left}", what.0, what.1))
    }).collect()
}
fn sum(count: &Count) -> i32 {
    count.values().sum()
}

pub fn save(engine: &mut Engine, file: &Path) {
    let seen = engine.seen();
    let mut stood = Count::new();
    for unit in seen.units.iter() {
        *stood.entry((name(engine, seen.kinds.get(&unit.kind)), unit.player)).or_default() += 1;
    }
    engine.arena.saving = Some(Saving { file: file.to_owned(), before: changed(file), stood });
    engine.send(Command::Arena { save: true, file: file.to_owned() });
}
pub fn open(engine: &mut Engine, file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else {
        engine.arena.said = Some(("Файл расстановки не читается".to_owned(), Instant::now()));
        return;
    };
    engine.arena.opening = Some(Opening { want: wanted(&text), placed: Vec::new(), refused: 0, from: None });
    engine.send(Command::Arena { save: false, file: file.to_owned() });
}
fn changed(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|data| data.modified()).ok()
}

pub fn poll(engine: &mut Engine) {
    if let Some(saving) = engine.arena.saving.take() {
        // a moment later: the file is whole then
        if changed(&saving.file).is_some_and(|at| Some(at) != saving.before && at.elapsed().is_ok_and(|since| since.as_millis() > 200)) {
            let kept = wanted(&std::fs::read_to_string(&saving.file).unwrap_or_default());
            engine.arena.left = without(&saving.stood, &kept);
            engine.arena.said = Some((format!("Сохранено юнитов: {}", sum(&kept)), Instant::now()));
            crate::write_runtime_log(&format!("[ENGINE] arena kept {} of {}, not: {}", sum(&kept), sum(&saving.stood), engine.arena.left.join(", ")));
        } else {
            engine.arena.saving = Some(saving);
        }
    }
    let Some(mut opening) = engine.arena.opening.take() else { return };
    let seen = engine.seen();
    for (tag, kind) in opening.placed.iter_mut().filter(|placed| placed.1.is_none()) {
        *kind = seen.units.iter().find(|unit| unit.tag == *tag).map(|unit| (name(engine, seen.kinds.get(&unit.kind)), unit.player));
    }
    if opening.from.is_none() && opening.placed.iter().any(|placed| placed.1.is_some()) {
        opening.from = Some(seen.at);
    }
    let all = opening.placed.len() + opening.refused >= sum(&opening.want) as usize && opening.placed.iter().all(|placed| placed.1.is_some());
    // a hero has 40 loops to come (`arrive` of play/live.rs)
    if !all && opening.from.is_none_or(|from| seen.at < from + 48) {
        engine.arena.opening = Some(opening);
        return;
    }
    let mut stand = Count::new();
    for what in opening.placed.iter().filter_map(|placed| placed.1.clone()) {
        *stand.entry(what).or_default() += 1;
    }
    let left = without(&opening.want, &stand);
    let mut said = format!("Поставлено {} из {}", sum(&stand), sum(&opening.want));
    if !left.is_empty() {
        said += &format!(". Не удалось: {}", left.iter().take(5).cloned().collect::<Vec<_>>().join(", "));
        if left.len() > 5 {
            said += &format!(" и ещё {}", left.len() - 5);
        }
    }
    crate::write_runtime_log(&format!("[ENGINE] arena stands {} of {}, not: {}", sum(&stand), sum(&opening.want), left.join(", ")));
    engine.arena.left = left;
    engine.arena.said = Some((said, Instant::now()));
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
