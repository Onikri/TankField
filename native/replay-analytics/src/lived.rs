//! A match that went another way than its replay: from a loop on the engine played it with something changed (the laboratory, bin/fight-lab.rs).
//! What the replay's tracker tells of a match (who was born, who fell, what the map's scripts said) is told here by the engine's own streams, so
//! that everything that judges a match judges this one too.
use crate::source::*;
use crate::telemetry::*;
use hots_hsim::{HsimReader, UnitRecord};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// `keeps`: the players who still do what the replay has of them.
pub fn lived(source: &Source, cut: Cut, keeps: &[u8]) -> Result<Source> {
    let mut game = source.game.clone();
    let from = cut.from;
    game.stats.retain(|s| s.at <= from);
    game.units.retain(|u| u.at <= from);
    for u in &mut game.units { if u.gone.is_some_and(|g| g.0 > from) { (u.gone, u.killer) = (None, 0) } }
    game.revived.retain(|r| r.0 <= from);
    game.commands.retain(|c| c.at <= from || keeps.contains(&c.player));
    game.scores.clear();
    game.winner = None;
    (game.end, game.over) = (cut.until, cut.until);
    let head = source.files.stream("", Some(&Cut { bytes: [hots_hsim::hsim::HSIM_HEADER_SIZE as u64; 3], ..cut.clone() }))?;
    births(head, from, cut.until, &source.types, &mut game)?;
    // the scripts' own words; they are in the stream of the fights when the player that played it writes them
    let mut fight = CombatReader::new(source.files.stream(".combat", Some(&cut))?)?;
    fight.advance(cut.until, &mut Vec::new())?;
    game.stats.extend(fight.stats.drain(..).filter(|s| s.at > from));
    Ok(Source { files: source.files.clone(), game, catalog: source.catalog.clone(), types: source.types.clone(), cut: Some(cut) })
}
/// A match nobody recorded: the computer's heroes played it in the engine (`--live` with PLAY_COMBAT=1), there is only what the engine wrote.
/// `map`: its title as a replay has it. Nobody clicked, so there are no commands; who won is not known unless a core fell.
pub fn without_replay(stream: PathBuf, map: &str) -> Result<Source> {
    let files = Files { stream, replay: PathBuf::new() };
    let (catalog, types) = beside(&files)?;
    let mut fight = CombatReader::new(files.stream(".combat", None)?)?;
    fight.advance(u32::MAX, &mut Vec::new())?;
    let mut game = Game { map: map.into(), stats: std::mem::take(&mut fight.stats), ..Game::default() };
    game.gates = game.stats.iter().find(|s| s.name == "GatesOpen").ok_or("ворота не открылись")?.at;
    let chosen: Vec<(u8, String)> = game.named("PlayerSpawned").map(|s| (s.number("PlayerID") as u8, s.text("Hero").to_owned())).collect();
    let mut tags: HashMap<u8, Vec<u32>> = HashMap::new();
    let mut frames = HsimReader::new(files.stream("", None)?).map_err(|e| e.to_string())?;
    while let Some(f) = frames.next_frame().map_err(|e| e.to_string())? {
        game.end = f.loop_index();
        for r in f.units_bytes().chunks_exact(64) {
            let r = UnitRecord::from_slice(r).map_err(|e| e.to_string())?;
            if !(1..=10).contains(&r.player) || !chosen.iter().any(|c| c.0 == r.player && types.get(&r.type_id) == Some(&c.1)) { continue }
            let own = tags.entry(r.player).or_default();
            if !own.contains(&r.tag) { own.push(r.tag) }
        }
    }
    game.over = game.end;
    game.heroes = (1..=10u8).filter_map(|p| { let unit = chosen.iter().find(|c| c.0 == p)?.1.clone(); Some(Hero { place: p, team: (p - 1) / 5, name: unit.trim_start_matches("Hero").to_owned(), tags: tags.remove(&p)?, unit }) }).collect();
    if game.heroes.len() != 10 { return Err(format!("в матче героев: {}, а не 10", game.heroes.len())) }
    births(files.stream("", None)?, 0, game.end, &types, &mut game)?;
    if let Some((at, side)) = game.units.iter().filter(|u| u.kind == "KingsCore" && matches!(u.player, 11 | 12)).filter_map(|u| Some((u.gone?.0, u.player - 11))).min() { (game.over, game.winner) = (at, Some(1 - side)) }
    Ok(Source { files, game, catalog, types, cut: None })
}
fn births(from_file: Box<dyn std::io::Read>, from: Tick, until: Tick, types: &HashMap<u32, String>, game: &mut Game) -> Result<()> {
    let mut frames = HsimReader::new(from_file).map_err(|e| e.to_string())?;
    let mut here: HashMap<u32, (usize, [f32; 2], bool)> = game.units.iter().enumerate().filter(|(_, u)| u.gone.is_none()).map(|(k, u)| (u.tag, (k, u.place, true))).collect();
    let heroes: Vec<u32> = game.heroes.iter().flat_map(|h| h.tags.iter().copied()).collect();
    let known: HashSet<u32> = game.units.iter().map(|u| u.tag).collect();
    let mut dead: HashMap<u32, bool> = HashMap::new();
    while let Some(f) = frames.next_frame().map_err(|e| e.to_string())? {
        let at = f.loop_index();
        if at > until { break }
        if at <= from { continue }
        for u in here.values_mut() { u.2 = false }
        for r in f.units_bytes().chunks_exact(64) {
            let r = UnitRecord::from_slice(r).map_err(|e| e.to_string())?;
            let lives = alive(&r);
            if heroes.contains(&r.tag) {
                // a dead hero keeps its unit
                if dead.insert(r.tag, !lives) == Some(true) && lives { game.revived.push((at, r.tag, place(&r))) }
                if !known.contains(&r.tag) && !here.contains_key(&r.tag) {
                    game.units.push(Born { at, tag: r.tag, kind: types.get(&r.type_id).cloned().unwrap_or_default(), player: r.player, place: place(&r), gone: None, killer: 0 });
                    here.insert(r.tag, (game.units.len() - 1, place(&r), true));
                }
                if let Some(u) = here.get_mut(&r.tag) { (u.1, u.2) = (place(&r), true) }
                continue;
            }
            if !lives { continue }
            let u = here.entry(r.tag).or_insert_with(|| {
                game.units.push(Born { at, tag: r.tag, kind: types.get(&r.type_id).cloned().unwrap_or_default(), player: r.player, place: place(&r), gone: None, killer: 0 });
                (game.units.len() - 1, place(&r), true)
            });
            (u.1, u.2) = (place(&r), true);
        }
        here.retain(|_, u| { if !u.2 { game.units[u.0].gone = Some((at, u.1)) } u.2 });
    }
    Ok(())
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
