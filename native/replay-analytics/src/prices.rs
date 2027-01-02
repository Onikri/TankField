//! What a press was worth: the engine plays the match by its record, goes back to where a button was pressed and plays the same seconds without it.
//! Everybody else does what the replay has of them, so the difference is that press's doing, whatever it does: also a buff, a jump, a shield or a
//! creature, which the record alone cannot judge. When there was a better moment near it, or a moment that was let go by, the same button is
//! pressed there and the outcome compared as well. People would have answered otherwise the longer it lasts: only the first seconds are counted.
//! The unit is a hero's life: +1 is one whole hero more on the own side than without the press.
use hots_hsim::{hsim::HSIM_HEADER_SIZE, HsimReader, UnitRecord};
use crate::source::Fight;
use crate::{j_buttons::Verdict, lab::*, recording::*, report::*, source::*, telemetry::*, *};
use serde::{Deserialize, Serialize};

/// Below this nothing is to be seen: a tenth of a hero.
pub const SEEN: f64 = 0.1;
/// How long before an ability is paid for the player may have asked for it.
const ASKED: Tick = 3 * SECOND;

/// How the ten stood at the end of the seconds that are counted.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Stand { /// the sum of the heroes' shares of life, own side less the other
    pub life: f64, pub own_dead: u32, pub their_dead: u32, pub damage: f64 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Priced { pub at: Tick, pub player: u8, pub hero: String, pub ability: String, pub slot: String, pub verdict: Verdict, pub why: String, pub with: Stand, pub without: Option<Stand>, /// the moment the record speaks of as the better one
    pub better_at: Option<Tick>, pub better: Option<Stand>, pub price: Option<f64>, pub better_price: Option<f64>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub refused: Vec<String> }
#[derive(Clone, Copy, PartialEq)]
enum Way { With, Without, Better }
/// One to be priced. `paid`: when the ability went off, none for an ultimate that was not pressed. `asks`: every loop the player asked for it around
/// then, up to `free`, from where on the button is his again. `clocks`: what begins to run when it goes off.
struct Item { player: u8, slot: String, paid: Option<Tick>, asks: Vec<Tick>, free: Tick, clocks: Vec<String>, better: Option<(Tick, u8)>, told: Priced }

/// The loops in which the player's ability went off, whatever was asked for.
fn went_off(files: &Files, tags: &[(u8, u8, Vec<u32>)], player: u8, clocks: &[String], from: Tick, until: Tick) -> Result<Vec<Tick>> {
    let mut facts = FactsReader::new(files.stream(".facts", None)?)?;
    facts.advance(from, &mut Vec::new())?;
    let mut out = Vec::new();
    for t in from + 1..=until {
        let mut changes = Vec::new();
        facts.advance(t, &mut changes)?;
        let begun = |c: &Change| match c { Change::Cooldown { name, before, now } if *before <= 0 && *now > 0 => Some(*name), Change::Charge { name, before, now } if now > before => Some(*name), _ => None };
        if changes.iter().any(|(unit, c)| tags.iter().any(|h| h.0 == player && h.2.contains(unit)) && begun(c).is_some_and(|n| clocks.contains(&facts.facts.names[n as usize]))) { out.push(t) }
    }
    Ok(out)
}
/// Read from the laboratory's own stream while its engine stands still. `tags`: the units each hero has in the match.
fn stand(files: &Files, tags: &[(u8, u8, Vec<u32>)], player: u8, from: Tick, until: Tick) -> Result<Stand> {
    let who = |tag: u32| tags.iter().find(|h| h.2.contains(&tag));
    let own = tags.iter().find(|h| h.0 == player).map(|h| h.1);
    let mut s = Stand::default();
    let mut frames = HsimReader::new(files.stream("", Some(&Cut { from, until, bytes: [HSIM_HEADER_SIZE as u64; 3], tails: tails(files, from, until, ends(files, until - 1)?)?.tails }))?).map_err(|e| e.to_string())?;
    let frame = frames.next_frame().map_err(|e| e.to_string())?.filter(|f| f.loop_index() == until).ok_or("в потоке нет нужного такта")?;
    let mut lives = [0.0f64; 10];
    for r in frame.units_bytes().chunks_exact(64) {
        let r = UnitRecord::from_slice(r).map_err(|e| e.to_string())?;
        if let Some(h) = who(r.tag).filter(|h| alive(&r) && r.life_max > 0 && lives[h.0 as usize - 1] == 0.0) { lives[h.0 as usize - 1] = (1.0 - r.life_damage as f64 / r.life_max as f64).max(0.0) }
    }
    for h in tags { let x = lives[h.0 as usize - 1]; s.life += if Some(h.1) == own { x } else { -x } }
    let mut combat = CombatReader::new(files.stream(".combat", None)?)?;
    combat.advance(from, &mut Vec::new())?;
    let mut fights = Vec::new();
    combat.advance(until, &mut fights)?;
    for f in fights { if let Fight::Damage(d) = f {
        let (Some(victim), Some(by)) = (who(d.victim), tags.iter().find(|h| h.0 == d.player)) else { continue };
        if d.killed { if Some(victim.1) == own { s.own_dead += 1 } else { s.their_dead += 1 } }
        if by.1 != victim.1 { let x = (cells(d.amount) + cells(d.absorbed)) as f64; s.damage += if Some(by.1) == own { x } else { -x } }
    } }
    (s.life, s.damage) = (round(s.life), s.damage.round());
    Ok(s)
}
/// The same from the match as it was analysed: the fight repeated by the laboratory has to agree with it.
fn agrees(rec: &Recording, player: u8, until: Tick, s: &Stand) -> bool {
    let life: f64 = (1..=10u8).map(|p| { let h = rec.hero(p, until); let x = if h.alive && h.life_max > 0.0 { (h.life / h.life_max) as f64 } else { 0.0 }; if rec.team(p) == rec.team(player) { x } else { -x } }).sum();
    (life - s.life).abs() < 0.01
}

/// What is to be priced. `slots`: "Heroic", "all" or several with commas; `at`: seconds after the gates; `image`: the engine's version, as `lab::image_of` has it.
#[derive(Clone, Debug)]
pub struct Asked { pub slots: String, pub player: Option<u8>, pub at: Option<u32>, pub seconds: u32, pub image: String }
impl Default for Asked { fn default() -> Self { Self { slots: HEROIC.into(), player: None, at: None, seconds: 8, image: image_of(98785) } } }

/// `files`: the whole match, played and written. `tell`: how many of how many presses are done.
pub fn price(files: Files, asked: &Asked, tell: &dyn Fn(usize, usize)) -> Result<Vec<Priced>> {
    let replay = files.replay.clone();
    let source = Source::open(files)?;
    let mut pipeline = AnalyticsPipeline::new(&source);
    drive(&source, &mut pipeline, None)?;
    // all presses are asked for, not only those the report keeps
    let slots = &asked.slots;
    let (report, rec) = pipeline.finish();
    let gates = source.game.gates;
    let long = SECOND * asked.seconds;
    let (only, when) = (asked.player, asked.at.map(|s| gates + SECOND * s));
    let wanted = |player: u8, slot: &str, at: Tick| (slots == "all" || slots.split(',').any(|s| s == slot)) && only.is_none_or(|p| p == player) && when.is_none_or(|t| at.abs_diff(t) <= 3 * SECOND);
    let hero = |p: u8| source.game.heroes[p as usize - 1].name.clone();
    let mut items: Vec<Item> = report.presses.iter().filter(|p| wanted(p.player, &p.slot, p.at)).map(|p| {
        let better = p.aim.filter(|_| p.verdict == Verdict::Few && p.best > p.reach && p.best_at.abs_diff(p.ordered) >= SECOND / 2).map(|a| (p.best_at, a));
        // the next time he used it is not taken from him
        let next = report.presses.iter().filter(|x| x.player == p.player && x.ability == p.ability && x.at > p.at).map(|x| x.at).min();
        let free = next.map_or(Tick::MAX, |n| (p.at + n) / 2).min(p.at + long);
        Item { player: p.player, slot: p.slot.clone(), paid: Some(p.at), asks: rec.asks(p.player, &p.ability, p.at.saturating_sub(ASKED), free), free, clocks: rec.clocks(p.player, &p.ability), better, told: Priced { at: p.at, player: p.player, hero: hero(p.player), ability: p.ability.clone(), slot: p.slot.clone(), verdict: p.verdict, why: p.why.clone(), better_at: better.map(|b| b.0), ..Priced::default() } }
    }).collect();
    items.extend(report.missed_presses.iter().filter(|m| wanted(m.player, HEROIC, m.at)).filter_map(|m| Some(Item { player: m.player, slot: HEROIC.into(), paid: None, asks: Vec::new(), free: m.at, clocks: rec.clocks(m.player, &m.ability), better: Some((m.at, m.aim?)), told: Priced { at: m.at, player: m.player, hero: hero(m.player), ability: m.ability.clone(), slot: HEROIC.into(), why: m.why.clone(), better_at: Some(m.at), ..Priced::default() } })));
    let begins = |i: &Item| i.paid.map_or(Tick::MAX, |p| i.asks.first().map_or(p, |a| p.min(*a))).min(i.better.map_or(Tick::MAX, |b| b.0)).saturating_sub(1);
    let ends_at = |i: &Item| (i.paid.unwrap_or(0).max(i.better.map_or(0, |b| b.0)) + long).min(rec.end().saturating_sub(10));
    items.sort_by_key(|i| begins(i));
    items.retain(|i| ends_at(i) > begins(i));
    if items.is_empty() { return Err("нечего оценивать: таких нажатий нет".into()) }
    let tags: Vec<(u8, u8, Vec<u32>)> = source.game.heroes.iter().map(|h| (h.place, h.team, h.tags.clone())).collect();

    let mut p = Engine::start(&asked.image, "price", &[])?;
    p.say(&format!("open\t{}\t{}", replay.display(), p.stream.display()))?;
    p.wait("LIVE ready", 180)?;
    let own = p.files(&replay);
    let (total, mut apart) = (items.len(), 0);
    for (k, i) in items.iter_mut().enumerate() {
        let (from, until) = (begins(i), ends_at(i));
        for way in [Way::With, Way::Without, Way::Better] {
            if way == Way::Without && i.paid.is_none() || way == Way::Better && i.better.is_none() { continue }
            p.go(from)?;
            p.refused.clear();
            // when the recorded player is not heard: only in the loops he asks for this, the rest he goes on doing
            let mut deaf: Vec<(Tick, Tick)> = if way == Way::With { Vec::new() } else { i.asks.iter().map(|a| (a - 1, a + 1)).collect() };
            if let (Way::Better, Some((at, _))) = (way, i.better) { deaf.push((at, at + SECOND / 2)) }
            deaf.sort_unstable();
            let mut steps: Vec<(Tick, String)> = Vec::new();
            let mut heard = 0;
            for (a, b) in deaf { if a > heard || steps.is_empty() { steps.extend([(a, format!("recorded {} 0", i.player)), (b, format!("recorded {} 1", i.player))]) } else if let Some(l) = steps.last_mut() { l.0 = l.0.max(b) } heard = heard.max(b) }
            if let (Way::Better, Some((at, aim))) = (way, i.better) { steps.push((at, format!("press {} {} {}", i.player, i.slot, rec.hero(aim, at).tag))) }
            // at one loop: first he is not heard, then the engine presses
            steps.sort_by_key(|s| (s.0, s.1.starts_with("press")));
            for (at, line) in steps { p.go(at.max(from))?; p.say(&line)? }
            p.go(until + 8)?;
            let s = stand(&own, &tags, i.player, from, until)?;
            // whether it did go off, or did not, is seen in the engine and not believed
            let off = went_off(&own, &tags, i.player, &i.clocks, from, until)?;
            match way {
                Way::With if i.paid.is_some_and(|t| !off.contains(&t)) => i.told.refused.push("в повторе не сработала вовремя".into()),
                Way::Without if off.iter().any(|t| *t <= i.free) => i.told.refused.push("убрать нажатие не удалось".into()),
                Way::Better if !i.better.is_some_and(|b| off.iter().any(|t| b.0 <= *t && *t <= b.0 + ASKED)) => i.told.refused.push("в лучший момент не сработала".into()),
                _ => {}
            }
            match way { Way::With => { apart += !agrees(&rec, i.player, until, &s) as u32; i.told.with = s } Way::Without => i.told.without = Some(s), Way::Better => i.told.better = Some(s) }
            i.told.refused.extend(p.refused.iter().cloned());
            // Back before what was changed: from here on the engine would play the changed match to the next press. Going forward it does once more
            // what was done there, till something else is asked for: that he is heard, as he is anyway.
            if way != Way::With { p.go(from)?; p.say(&format!("recorded {} 1", i.player))? }
        }
        tell(k + 1, total);
    }
    if apart > 0 { return Err(format!("повтор разошёлся с разобранным матчем в {apart} местах из {total}: ценам верить нельзя")) }
    let mut all: Vec<Priced> = items.into_iter().map(|i| i.told).collect();
    for x in &mut all {
        x.price = x.without.filter(|_| x.refused.iter().all(|r| r.starts_with("в лучший"))).map(|w| round(x.with.life - w.life));
        x.better_price = x.better.filter(|_| x.refused.is_empty()).map(|b| round(b.life - x.with.life));
    }
    Ok(all)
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
