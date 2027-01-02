//! What a hero wants in a fight, for the next three seconds: away (`Go`), to strike from as far as he can and let nobody come at him (`Hold`), or at them
//! whatever it costs (`In`). It is chosen by what was learned from trials (tools/aitrain/learn.py): one and the same moment of a real match played on with each
//! of them, some thousand times over; what a trial brought more than the rules did is told from what the hero sees by small trees of questions (will.tsv).
//! Where nothing is told to be better than the rules, the rules go on.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Will { Rules, Go, Hold, In }
pub const ALL: [(&str, Will); 3] = [("go", Will::Go), ("hold", Will::Hold), ("in", Will::In)];
/// For so many loops he stays with it, as in the trials.
const LASTS: u32 = 48;
/// By player: what he wants, until which loop; and his part of life every half second, the last one first.
#[derive(Clone, Copy)]
pub struct Kept { wants: [(Will, u32); 11], lives: [[f32; 5]; 11], told: [u32; 11] }
const NOTHING: Kept = Kept { wants: [(Will::Rules, 0); 11], lives: [[-1.0; 5]; 11], told: [0; 11] };
static mut KEEP: Kept = NOTHING;
pub unsafe fn forget() { KEEP = NOTHING }
pub unsafe fn keep() -> Kept { KEEP }
pub unsafe fn put_back(k: Kept) { KEEP = k }

pub const MANY: usize = 34;
/// What he goes by; the trials are read under the same names.
pub const NAMES: [&str; MANY] = ["life", "life_k", "lost_1s", "lost_2s", "mana", "healer", "reach", "foes", "foes_near", "foes_reach_me", "ours", "ours_near", "foes_part", "ours_part", "foes_life_k", "ours_life_k",
    "nearest", "weakest", "weakest_in_reach", "dies_in", "kills_in", "foes_heavy", "foes_heavy_ready", "ours_heavy", "ours_heavy_ready", "held", "foes_held", "their_tower", "our_tower", "way_home", "levels", "our_healer", "their_healer", "foes_unseen"];
pub(super) unsafe fn sight(player: u8, me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky) -> [f32; MANY] {
    let mates: Vec<&Body> = ours.iter().filter(|o| o.tag != me.tag).collect();
    let lives = KEEP.lives[player as usize];
    let lost = |k: usize| if lives[k] >= 0.0 { (lives[k] - me.part).max(0.0) } else { 0.0 };
    let sum = |v: &mut dyn Iterator<Item = f32>| v.sum::<f32>();
    let weakest = foes.iter().min_by(|a, b| a.life.total_cmp(&b.life));
    let at_me: f32 = sum(&mut foes.iter().filter(|f| gap(me, f) < f.reach + 4.0).map(|f| captain::hurts(f.tag)));
    let at_him: f32 = weakest.map_or(0.0, |w| sum(&mut ours.iter().filter(|o| gap(o, w) < o.reach + 3.0).map(|o| captain::hurts(o.tag))));
    let heavy = |all: &mut dyn Iterator<Item = u32>| all.map(|t| weighty(t)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let (theirs, own) = (heavy(&mut foes.iter().map(|f| f.tag)), heavy(&mut ours.iter().map(|o| o.tag)));
    let tower = |red: bool| sky.towers.iter().filter(|t| t.0 == red).map(|t| away(t.1, me.at) - t.2).fold(30.0, f32::min).max(-10.0);
    let homes = [home(1), home(6)];
    let level = captain::level(me.tag) as f32;
    let alive = (1..=10u8).filter(|p| red(*p) == Some(!side)).filter_map(|p| fighter(p)).filter(|t| there(*t).is_ok() && native(UNIT_ALIVE, &[&(*t as u64) as *const u64 as u64]) as u8 != 0).count();
    let mana = if property(me.tag, 6) > 0.0 { property(me.tag, ENERGY_PART) / 100.0 } else { 1.0 };
    [me.part, me.life / 1000.0, lost(2), lost(4), mana, me.heals as u8 as f32, me.reach,
        foes.len() as f32, foes.iter().filter(|f| gap(me, f) < 9.0).count() as f32, foes.iter().filter(|f| gap(me, f) < f.reach + 1.5).count() as f32,
        mates.len() as f32, mates.iter().filter(|f| gap(me, f) < 9.0).count() as f32,
        sum(&mut foes.iter().map(|f| f.part)), sum(&mut ours.iter().map(|f| f.part)), sum(&mut foes.iter().map(|f| f.life)) / 1000.0, sum(&mut ours.iter().map(|f| f.life)) / 1000.0,
        foes.iter().map(|f| gap(me, f)).fold(16.0, f32::min), foes.iter().map(|f| f.part).fold(1.0, f32::min), foes.iter().filter(|f| gap(me, f) < me.reach + 1.5).map(|f| f.part).fold(1.5, f32::min),
        (me.life / at_me.max(1.0)).min(30.0), weakest.map_or(30.0, |w| (w.life / at_him.max(1.0)).min(30.0)),
        theirs.0 as f32, theirs.1 as f32, own.0 as f32, own.1 as f32, held(me.tag), foes.iter().filter(|f| held(f.tag) > 0.2).count() as f32,
        tower(!side), tower(side), away(me.at, homes[side as usize]) / (away(me.at, homes[0]) + away(me.at, homes[1])).max(1.0),
        level - foes.iter().map(|f| captain::level(f.tag) as f32).fold(0.0, f32::max).max(if foes.is_empty() { level } else { 0.0 }),
        mates.iter().any(|o| o.heals) as u8 as f32, foes.iter().any(|f| f.heals) as u8 as f32, alive.saturating_sub(foes.len()) as f32]
}
/// Asked every loop for each hero on our level.
pub(super) unsafe fn of(player: u8, me: &Body, foes: &[Body], ours: &[Body], side: bool, sky: &Sky) -> Will {
    let (now, p) = (super::super::super::LOOP, player as usize);
    if now % 8 == 0 && KEEP.told[p] != now { KEEP.told[p] = now; KEEP.lives[p].rotate_right(1); KEEP.lives[p][0] = me.part }
    let (wants, until) = KEEP.wants[p];
    if now < until { return if foes.is_empty() { Will::Rules } else { wants } }
    let more = numbers(side).will;
    if more <= 0.0 || foes.is_empty() || now % 4 != 0 { return Will::Rules }
    let known = MODEL.read().unwrap();
    let Some(model) = known.as_ref().or(OWN_MODEL.as_ref()) else { return Will::Rules };
    let x = sight(player, me, foes, ours, side, sky);
    let (best, k) = (0..3).map(|k| (model.0[k].tells(&x), k)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    // the rules, too, are gone by for a while: asked again every quarter of a second he would be drawn out sooner or later
    let will = if best > more { ALL[k].1 } else { Will::Rules };
    KEEP.wants[p] = (will, now + if will == Will::Rules { LASTS / 4 } else { LASTS });
    if who_says() { eprintln!("WHO {now} {player} wants {will:?} {best:.2}") }
    will
}
/// What the hero with this unit wants just now.
pub(super) unsafe fn wants(tag: u32) -> Will {
    (1..=10u8).find(|p| fighter(*p) == Some(tag)).map(|p| KEEP.wants[p as usize]).filter(|w| super::super::super::LOOP < w.1).map_or(Will::Rules, |w| w.0)
}

/// Trees of questions: each a list of (what, less than, the next question if so, if not; what it tells when there is none).
struct Tree(Vec<(i32, f32, usize, usize, f32)>);
struct Choice { all: f32, trees: Vec<Tree> }
impl Choice {
    fn tells(&self, x: &[f32; MANY]) -> f32 {
        self.all + self.trees.iter().map(|t| { let mut k = 0; loop { let q = &t.0[k]; if q.0 < 0 { break q.4 } k = if x[q.0 as usize] <= q.1 { q.2 } else { q.3 } } }).sum::<f32>()
    }
}
struct Model([Choice; 3]);
/// A line `NAME all VALUE`, and one `NAME QUESTION QUESTION ...` for every tree, a question being `what:less than:yes:no:tells` (`-1` for `what`: it tells).
fn read(text: &str) -> Option<Model> {
    let mut m = Model([const { Choice { all: 0.0, trees: Vec::new() } }; 3]);
    let mut any = false;
    for l in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let mut w = l.split_whitespace();
        let name = w.next()?;
        let k = ALL.iter().position(|a| a.0 == name)?;
        let rest: Vec<&str> = w.collect();
        if rest.first() == Some(&"all") { m.0[k].all = rest.get(1)?.parse().ok()?; any = true; continue }
        m.0[k].trees.push(Tree(rest.iter().map(|q| {
            let mut p = q.split(':');
            let what = p.next()?;
            let what = if what == "-1" { -1 } else { NAMES.iter().position(|n| *n == what)? as i32 };
            Some((what, p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        }).collect::<Option<Vec<_>>>()?));
    }
    any.then_some(m)
}
static OWN_MODEL: std::sync::LazyLock<Option<Model>> = std::sync::LazyLock::new(|| read(include_str!("will.tsv")));
static MODEL: std::sync::RwLock<Option<Model>> = std::sync::RwLock::new(None);
/// `will PLAYER go|hold|in LOOPS`: a trial; `will model FILE`: another one than ours; `will see FILE`: what everybody sees at this moment, a line for each.
pub unsafe fn told(text: &str) {
    let w: Vec<&str> = text.split_whitespace().collect();
    if let Some(file) = text.strip_prefix("model ") {
        let model = std::fs::read_to_string(file.trim()).ok().and_then(|t| read(&t));
        if model.is_none() { println!("LIVE refused will model") }
        *MODEL.write().unwrap() = model
    } else if let Some(file) = text.strip_prefix("see ") {
        let mut out = format!("player\thero\t{}\n", NAMES.join("\t"));
        // to look is not to play: the missiles keep the places they had
        let were = (*std::ptr::addr_of!(WERE)).clone();
        let all = flying(None);
        WERE = were;
        for p in 1..=10u8 { given_back(|| {
            let (Some(tag), Some(side)) = (fighter(p), red(p)) else { return };
            if !there(tag).is_ok_and(|u| in_play(u)) || native(UNIT_ALIVE, &[&(tag as u64) as *const u64 as u64]) as u8 == 0 { return }
            let sky = all.view(p);
            let me = body(tag);
            let (foes, ours) = (heroes(Some(p), !side, me.at, 16.0), heroes(None, side, me.at, 14.0));
            if foes.is_empty() { return }
            let name = string(passing(native(UNIT_TYPE, &[&(tag as u64) as *const u64 as u64]) as u64) as u32);
            out += &format!("{p}\t{name}\t{}\n", sight(p, &me, &foes, &ours, side, &sky).iter().map(|v| format!("{v:.4}")).collect::<Vec<_>>().join("\t"));
        }) }
        let file = file.trim();
        let _ = std::fs::write(format!("{file}~"), out).and_then(|_| std::fs::rename(format!("{file}~"), file));
    } else if let [player, will, loops] = w[..] {
        let (Ok(p), Some(will), Ok(loops)) = (player.parse::<usize>(), ALL.iter().find(|a| a.0 == will).map(|a| a.1), loops.parse::<u32>()) else { return println!("LIVE refused will {text}") };
        if (1..=10).contains(&p) { KEEP.wants[p] = (will, super::super::super::LOOP + loops) }
    } else { println!("LIVE refused will {text}") }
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
