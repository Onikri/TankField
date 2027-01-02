//! A fight of a replay gone through again and again, without a picture: an engine of its own opens the replay, goes to the moment, and from there on
//! the chosen heroes are led by the game's AI instead of the record, each time with other random numbers. Everything else is as it was: the map, the
//! towers, the minions, life, mana, cooldowns, what was in the air. First the match is let go on as it was recorded, to compare with.
use crate::{lab::*, source::*, telemetry::*};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// What a hero does from the moment on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part { /// what the record has of him
    #[default] Record, Ai, /// he is not there
    Away }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Asked { pub at: u32, pub seconds: u32, pub rounds: u32, pub difficulty: u8, /// by place, 1 to 10
    pub parts: Vec<Part>, pub image: String }
/// How the ten stood at its end. By place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Round { /// the share of life; 0: dead or not there
    pub lives: Vec<f32>, pub fell: Vec<u32>, pub damage: Vec<f32>, /// where he stood then; one who is dead: the middle of nowhere, 0 0
    #[serde(default)]
    pub at: Vec<[f32; 2]> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Told { pub asked: Asked, pub recorded: Option<Round>, pub rounds: Vec<Round> }
impl Round {
    fn side<T: Copy + std::iter::Sum<T>>(all: &[T], side: usize) -> T { all.iter().skip(5 * side).take(5).copied().sum() }
    pub fn dead(&self, side: usize) -> u32 { Self::side(&self.fell, side) }
    pub fn dealt(&self, side: usize) -> f32 { Self::side(&self.damage, side) }
    pub fn life(&self, side: usize) -> f32 { Self::side(&self.lives, side) }
    /// Who has lost fewer heroes; with the same losses nobody.
    pub fn winner(&self) -> Option<usize> { match self.dead(0).cmp(&self.dead(1)) { std::cmp::Ordering::Less => Some(0), std::cmp::Ordering::Greater => Some(1), _ => None } }
}
/// Read from the laboratory's own stream while its engine stands still.
fn end_of(files: &Files, heroes: &[Hero], from: Tick, until: Tick) -> Result<Round> {
    use hots_hsim::{hsim::HSIM_HEADER_SIZE, HsimReader, UnitRecord};
    let who = |tag: u32| heroes.iter().find(|h| h.tags.contains(&tag)).map(|h| h.place as usize - 1);
    let mut out = Round { lives: vec![0.0; 10], fell: vec![0; 10], damage: vec![0.0; 10], at: vec![[0.0; 2]; 10] };
    let tail = tails(files, from, until, ends(files, until - 1)?)?.tails;
    let mut frames = HsimReader::new(files.stream("", Some(&Cut { from, until, bytes: [HSIM_HEADER_SIZE as u64; 3], tails: tail }))?).map_err(|e| e.to_string())?;
    let frame = frames.next_frame().map_err(|e| e.to_string())?.filter(|f| f.loop_index() == until).ok_or("в потоке нет нужного такта")?;
    for r in frame.units_bytes().chunks_exact(64) {
        let r = UnitRecord::from_slice(r).map_err(|e| e.to_string())?;
        if let Some(k) = who(r.tag).filter(|_| alive(&r) && r.life_max > 0) { (out.lives[k], out.at[k]) = (out.lives[k].max((1.0 - r.life_damage as f32 / r.life_max as f32).max(0.0)), place(&r)) }
    }
    let mut combat = CombatReader::new(files.stream(".combat", None)?)?;
    combat.advance(from, &mut Vec::new())?;
    let mut fights = Vec::new();
    combat.advance(until, &mut fights)?;
    for f in fights { if let Fight::Damage(d) = f {
        let Some(victim) = who(d.victim) else { continue };
        out.fell[victim] += d.killed as u32;
        if let Some(by) = heroes.iter().find(|h| h.place == d.player).filter(|h| h.team != heroes[victim].team) { out.damage[by.place as usize - 1] += cells(d.amount) + cells(d.absorbed) }
    } }
    Ok(out)
}
/// `tell`: how many of how many rounds are done, that of the record among them, and what is known so far.
pub fn play(replay: &Path, asked: &Asked, tell: &mut dyn FnMut(usize, usize, &Told)) -> Result<Told> {
    let game = Game::read(replay, &schema()?)?;
    if game.heroes.len() != 10 { return Err("в матче должно быть десять героев".into()) }
    let long = SECOND * asked.seconds.clamp(3, 90);
    let (from, until, many) = (asked.at, asked.at + long, asked.rounds.clamp(1, 200) as usize);
    let part = |place: u8| asked.parts.get(place as usize - 1).copied().unwrap_or_default();
    if game.heroes.iter().all(|h| part(h.place) == Part::Record) { return Err("не выбрано, кого вести".into()) }
    let mut p = Engine::start(&asked.image, "rounds", &[])?;
    p.say(&format!("open\t{}\t{}", replay.display(), p.stream.display()))?;
    p.wait("LIVE ready", 180)?;
    let files = p.files(replay);
    let mut out = Told { asked: asked.clone(), ..Told::default() };
    tell(0, many + 1, &out);
    p.go(from)?;
    p.go(until + 8)?;
    out.recorded = Some(end_of(&files, &game.heroes, from, until)?);
    tell(1, many + 1, &out);
    for k in 1..=many {
        p.go(from)?;
        p.refused.clear();
        for h in &game.heroes {
            match part(h.place) {
                Part::Record => {}
                Part::Ai => { p.say(&format!("recorded {} 0", h.place))?; p.say(&format!("ai {} 1 {}", h.place, asked.difficulty))? }
                Part::Away => { p.say(&format!("recorded {} 0", h.place))?; for tag in h.tags.iter().take(1) { p.say(&format!("remove {tag}"))? } }
            }
        }
        p.say(&format!("seed {k}"))?;
        p.go(until + 8)?;
        if let Some(why) = p.refused.first() { return Err(format!("движок не принял: {why}")) }
        out.rounds.push(end_of(&files, &game.heroes, from, until)?);
        tell(k + 1, many + 1, &out);
    }
    Ok(out)
}
/// Between which shares the true one lies, for 95 of 100 such series (Wilson).
pub fn bounds(won: f32, many: usize) -> [f32; 2] {
    let (n, z) = (many as f32, 1.96f32);
    if many == 0 { return [0.0, 1.0] }
    let share = won / n;
    let middle = (share + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let half = z / (1.0 + z * z / n) * (share * (1.0 - share) / n + z * z / (4.0 * n * n)).sqrt();
    [(middle - half).max(0.0), (middle + half).min(1.0)]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_lost_fewer_has_won() {
        let round = |fell: [u32; 10]| Round { fell: fell.to_vec(), ..Round::default() };
        assert_eq!(round([1, 0, 0, 0, 0, 1, 1, 0, 0, 0]).winner(), Some(0));
        assert_eq!(round([1, 1, 0, 0, 0, 0, 0, 0, 0, 0]).winner(), Some(1));
        assert_eq!(round([1, 0, 0, 0, 0, 0, 0, 1, 0, 0]).winner(), None);
    }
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
