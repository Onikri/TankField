//! Two versions of the game side by side, each in a process of its own: nothing is started twice. First the numbers of the balance as each engine
//! has them, then the same trials in both: every button on a target that stands, ten seconds of attacks, duels of the engine's own players with the
//! same seeds. The engine is exact, so where the balance is the same the outcome is the same to the last bit: what differs is the patch's doing.
//! A duel says who wins with such an AI, not with people.
use crate::{context::seconds, lab::*, report::round, source::*, telemetry::*};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The stage: when the pair stands, when what is done to it begins (the engine keeps a point every 160 loops), how long.
const STANDS: Tick = 160;
const BEGINS: Tick = 320;
/// The middle of the arena (hots-formats, arena.rs, SQUARE), far from both bases: one is healed there.
const MIDDLE: &str = "94 80";
const BESIDE: &str = "98 80";
const PRESS: Tick = 8 * SECOND;
const ATTACK: Tick = 10 * SECOND;
const DUEL: Tick = 40 * SECOND;
const SLOTS: [&str; 5] = ["Ability1", "Ability2", "Ability3", "Trait", "Heroic"];

#[derive(Clone, Debug, Default, Deserialize)]
struct Data { heroes: BTreeMap<String, HeroKind>, behaviors: BTreeMap<String, Vec<String>>, abilities: Vec<Ability> }
type Numbers = BTreeMap<(String, String, String), String>;

/// What a trial came to: all of the first player's, against the target.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outcome { pub damage: f64, pub healing: f64, pub control: f64, pub taken: f64, /// seconds till the target died, till the hero did
    pub kills: Option<f64>, pub dies: Option<f64>, pub by: BTreeMap<String, f64>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub refused: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Changed { pub hero: String, pub family: String, pub entry: String, pub field: String, pub old: String, pub new: String, pub percent: Option<f64>, /// both versions have the entry
    pub both: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pair { pub hero: String, pub trial: String, pub old: Outcome, pub new: Outcome, pub same: bool }

struct Stage { player: Engine, data: Data, numbers: Numbers }
impl Stage {
    fn open(build: u32) -> Result<Self> {
        let start = (home()?.scene)(build)?;
        let mut player = Engine::start(&image_of(build), &build.to_string(), &[("PLAY_NUMBERS", "1".into())])?;
        player.say(&format!("open\t{}\t{}", start.display(), player.stream.display()))?;
        player.wait("LIVE ready", 180)?;
        player.go(STANDS)?;
        // the data is written only of a match somebody is in, and a field of our own may stand empty
        for l in ["recorded 0".to_owned(), format!("hero 1 HeroMuradin {MIDDLE} 1 ")] { player.say(&l)? }
        player.go(STANDS + 16)?;
        // on the way back it writes the data of the match
        player.go(STANDS)?;
        let files = player.files(&start);
        let read = |end: &str| std::fs::read_to_string(files.beside(end)).map_err(|e| format!("{build} {end}: {e}"));
        let data: Data = serde_json::from_str(&read(".catalog.json")?).map_err(|e| format!("{build}: {e}"))?;
        let numbers = read(".numbers.tsv")?.lines().filter_map(|l| { let mut w = l.split('\t'); Some(((w.next()?.to_owned(), w.next()?.to_owned(), w.next()?.to_owned()), w.next()?.to_owned())) }).collect();
        Ok(Self { player, data, numbers })
    }
    /// The hero and the target stand at `BEGINS`; the trials after it go back there.
    fn put(&mut self, hero: &str, against: &str, level: u32, talents: &str) -> Result<[u32; 2]> {
        let p = &mut self.player;
        p.go(STANDS)?;
        (p.placed.clear(), p.refused.clear());
        for l in ["recorded 0".to_owned(), "seed 1".into(), format!("hero 1 {hero} {MIDDLE} {level} {talents}"), format!("hero 6 {against} {BESIDE} {level} ")] { p.say(&l)? }
        p.go(BEGINS)?;
        match p.placed[..] { [a, b] => Ok([a, b]), _ => Err(format!("{hero}: герои не встали: {}", p.refused.join("; "))) }
    }
    fn trial(&mut self, does: &[String], long: Tick, tags: [u32; 2]) -> Result<Outcome> {
        let p = &mut self.player;
        p.go(BEGINS)?;
        p.refused.clear();
        for l in does { p.say(l)? }
        p.go(BEGINS + long)?;
        let files = p.files(Path::new(""));
        let (mut combat, mut facts) = (CombatReader::new(files.stream(".combat", None)?)?, FactsReader::new(files.stream(".facts", None)?)?);
        combat.advance(BEGINS, &mut Vec::new())?;
        facts.advance(BEGINS, &mut Vec::new())?;
        let mut o = Outcome { refused: p.refused.clone(), ..Outcome::default() };
        for t in BEGINS + 1..=BEGINS + long {
            let mut fights = Vec::new();
            combat.advance(t, &mut fights)?;
            facts.advance(t, &mut Vec::new())?;
            for f in fights { match f {
                Fight::Damage(d) => {
                    let into = (cells(d.amount) + cells(d.absorbed)) as f64;
                    if d.player == 1 && d.victim == tags[1] { o.damage += into; *o.by.entry(combat.effects[d.effect as usize].clone()).or_default() += into; if d.killed { o.kills.get_or_insert(seconds(t - BEGINS)); } }
                    if d.victim == tags[0] { o.taken += into; if d.killed { o.dies.get_or_insert(seconds(t - BEGINS)); } }
                }
                Fight::Heal(h) if h.player == 1 && h.vital == 0 => { let x = cells(h.amount) as f64; o.healing += x; *o.by.entry(combat.effects[h.effect as usize].clone()).or_default() += x }
                Fight::Heal(_) => {}
            } }
            let held = facts.facts.units.get(&tags[1]).is_some_and(|u| u.buffs.values().any(|b| b.on && b.caster == 1 && self.data.behaviors.get(&facts.facts.names[b.name as usize]).is_some_and(|k| k.iter().any(|k| HARD.contains(&k.as_str())))));
            if held { o.control += seconds(1) }
        }
        for v in [&mut o.damage, &mut o.healing, &mut o.control, &mut o.taken] { *v = round(*v) }
        o.by.retain(|_, v| { *v = round(*v); *v != 0.0 });
        Ok(o)
    }
    fn trials(&mut self, hero: &str, against: &str, level: u32, duels: u32) -> Result<Vec<(String, Outcome)>> {
        let mut out = Vec::new();
        let heroics: Vec<(String, String)> = self.data.heroes.get(hero).map(|h| h.talents.iter().filter(|t| t.0 == 4).map(|t| (format!("4:{}", t.1), t.2.clone())).collect()).unwrap_or_default();
        let ways = if heroics.is_empty() { vec![(String::new(), String::new())] } else { heroics };
        for (k, (talent, name)) in ways.iter().enumerate() {
            let tags = self.put(hero, against, level, talent)?;
            for slot in SLOTS.iter().filter(|s| k == 0 || **s == "Heroic") {
                // half of the life is gone, so a healing has something to heal
                let o = self.trial(&[format!("vitals {} 1000 500", tags[0]), format!("press 1 {slot} {},{}", tags[1], tags[0])], PRESS, tags)?;
                if o.refused.is_empty() { out.push((if *slot == "Heroic" && !name.is_empty() { format!("Heroic {name}") } else { (*slot).to_owned() }, o)) }
            }
            if k == 0 { out.push(("Attack".into(), self.trial(&[format!("order {} - 0 unit {}", tags[0], tags[1])], ATTACK, tags)?)) }
            for seed in 1..=duels { out.push((format!("Duel {talent} #{seed}"), self.trial(&[format!("seed {seed}"), "ai 1 1 13".into(), "ai 6 1 13".into()], DUEL, tags)?)) }
        }
        Ok(out)
    }
}

/// Whose an entry of the data is: said by the walk over the heroes' buttons, else by the longest name of a hero it begins with.
fn owner(data: &Data, entry: &str) -> String {
    let walked: BTreeSet<&str> = data.abilities.iter().filter(|a| a.ability == entry || a.effects.contains_key(entry) || a.behaviors.contains_key(entry) || a.unit == entry).map(|a| a.unit.as_str()).collect();
    let by = |unit: &str| data.heroes.iter().find(|h| h.1.unit == unit).map(|h| h.0.clone());
    if walked.len() == 1 { if let Some(h) = walked.first().and_then(|u| by(u)) { return h } }
    data.heroes.iter().flat_map(|(h, d)| [(h, h.as_str()), (h, d.unit.strip_prefix("Hero").unwrap_or(&d.unit))]).filter(|(_, n)| n.len() >= 3 && (entry.starts_with(n) || entry.strip_prefix("Hero").is_some_and(|e| e.starts_with(n)))).max_by_key(|x| x.1.len()).map_or_else(|| "общее".into(), |x| x.0.clone())
}
pub fn percent(old: f64, new: f64) -> Option<f64> { (old != 0.0).then(|| round(100.0 * (new - old) / old.abs())) }

/// What two versions of the game differ in.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Compared {
    pub old: u32, pub new: u32, pub against: String, pub level: u32, /// how many numbers of the balance each of them has
    pub numbers: [usize; 2], pub changed: Vec<Changed>, /// "what is new" and "what is gone", an entry a line
    pub lone: Vec<String>, pub heroes: Vec<String>, pub trials: Vec<Pair>, pub failed: Vec<String>, /// the effects the heroes' buttons make
    pub pressed: BTreeSet<String>,
}
#[derive(Clone, Debug)]
pub struct Asked { pub old: u32, pub new: u32, /// "changed", "all" or names with commas
    pub heroes: String, pub against: String, pub level: u32, pub duels: u32, /// the balance alone, without trials
    pub only_numbers: bool }
impl Default for Asked { fn default() -> Self { Self { old: 98785, new: 98858, heroes: "changed".into(), against: "Muradin".into(), level: 20, duels: 3, only_numbers: false } } }

/// `tell`: how many of how many heroes are done, and the last one's name.
pub fn compare(asked: &Asked, tell: &dyn Fn(usize, usize, &str)) -> Result<Compared> {
    let Asked { old, new, level, duels, .. } = *asked;
    let against = &asked.against;
    let (a, b) = std::thread::scope(|s| { let one = s.spawn(|| Stage::open(old)); let two = Stage::open(new); (one.join().unwrap_or(Err("сбой".into())), two) });
    let (mut a, mut b) = (a?, b?);
    let keys: BTreeSet<_> = a.numbers.keys().chain(b.numbers.keys()).cloned().collect();
    let mut changed: Vec<Changed> = keys.into_iter().filter(|k| a.numbers.get(k) != b.numbers.get(k)).map(|k| {
        let (x, y) = (a.numbers.get(&k).cloned().unwrap_or_default(), b.numbers.get(&k).cloned().unwrap_or_default());
        let share = x.parse().ok().zip(y.parse().ok()).and_then(|(x, y)| percent(x, y));
        Changed { hero: owner(&b.data, &k.1), family: k.0, entry: k.1, field: k.2, old: x, new: y, percent: share, both: true }
    }).collect();
    changed.sort_by(|x, y| (&x.hero, &x.entry, &x.field).cmp(&(&y.hero, &y.entry, &y.field)));
    // an entry only one of them has is told once, not by each of its numbers
    let has = |n: &Numbers, c: &Changed| n.range((c.family.clone(), c.entry.clone(), String::new())..).next().is_some_and(|(k, _)| k.0 == c.family && k.1 == c.entry);
    for k in 0..changed.len() { changed[k].both = has(&a.numbers, &changed[k]) && has(&b.numbers, &changed[k]) }
    let mut lone = BTreeSet::new();
    for c in &changed { if !has(&a.numbers, c) { lone.insert(format!("  {}: новое в {new}: {} {}", c.hero, c.family, c.entry)); } else if !has(&b.numbers, c) { lone.insert(format!("  {}: было только в {old}: {} {}", c.hero, c.family, c.entry)); } }
    let both: Vec<String> = b.data.heroes.keys().filter(|h| a.data.heroes.contains_key(*h)).cloned().collect();
    let heroes: Vec<String> = match asked.heroes.as_str() {
        "changed" => both.iter().filter(|h| changed.iter().any(|c| c.hero == **h)).cloned().collect(),
        "all" => both.clone(),
        names => { let names: Vec<String> = names.split(',').map(|n| n.trim().to_owned()).collect(); if let Some(no) = names.iter().find(|n| !both.contains(n)) { return Err(format!("нет героя {no}; есть: {}", both.join(", "))) } names }
    };
    let (mut pairs, mut failed): (Vec<Pair>, Vec<String>) = Default::default();
    let done = if asked.only_numbers { 0 } else { heroes.len() };
    tell(0, done, "");
    for (k, hero) in heroes[..done].iter().enumerate() {
        let (x, y) = std::thread::scope(|s| { let (a, against) = (&mut a, against); let one = s.spawn(move || a.trials(hero, against, level, duels)); let two = b.trials(hero, against, level, duels); (one.join().unwrap_or(Err("сбой".into())), two) });
        match (x, y) {
            (Ok(x), Ok(y)) => {
                let mut y: BTreeMap<String, Outcome> = y.into_iter().collect();
                for (trial, old) in x { if let Some(new) = y.remove(&trial) { pairs.push(Pair { hero: hero.clone(), trial, same: old == new, old, new }) } }
            }
            (Err(e), _) | (_, Err(e)) => failed.push(format!("{hero}: {e}")),
        }
        tell(k + 1, done, hero);
    }
    let pressed = a.data.abilities.iter().flat_map(|x| x.effects.keys().cloned()).collect();
    Ok(Compared { old, new, against: against.clone(), level, numbers: [a.numbers.len(), b.numbers.len()], changed, lone: lone.into_iter().map(|l| l.trim().to_owned()).collect(), heroes, trials: pairs, failed, pressed })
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
