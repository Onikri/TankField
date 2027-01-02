//! What the user's own guide for tanks teaches (site/guide: macro, positioning, vision, resources, teamfight, shot calling), as rules for the captain and
//! the hands. Each has a number of its own (hands.rs, `numbers!`) and stays on only when matches go better with it (tools/aitrain/strength.py --rules).
//! The figures in brackets are the chapters.
use super::*;

/// The red light (5.17, 5.18, 9.6): so many more of ours it takes for a fight here. A talent tier behind, and once more for the heroic abilities (10) and
/// the last talents (20); a healer without mana; under their towers. Under ours one less (3.5).
pub(super) unsafe fn red_light(side: bool, at: [f32; 2], tiers: (usize, usize), sky: &Sky) -> i32 {
    let (n, mut more) = (numbers(side), 0);
    if n.red > 0.0 {
        let (ours, theirs) = tiers;
        // [4, 7, 10, 13, 16, 20]: the third and the sixth
        if ours < theirs { more += 1 + ((ours < 3 && theirs >= 3) || (ours < 6 && theirs >= 6)) as i32 }
        let healers: Vec<Body> = heroes(None, side, at, 14.0).into_iter().filter(|b| b.heals).collect();
        if !healers.is_empty() && healers.iter().all(|h| property(h.tag, 6) > 0.0 && property(h.tag, ENERGY_PART) < 20.0) { more += 1 }
    }
    if n.walls > 0.0 {
        let under = |red: bool| sky.towers.iter().filter(|t| t.0 == red && away(t.1, at) < t.2 + 2.0).count();
        if under(!side) > 0 { more += 1 } else if under(side) > 0 { more -= 1 }
    }
    more
}
/// Not deep on their half when one does not see where they are (7.4, 8.5): 0 on ours, 1 from 62 hundredths of the way to their core on, and how many of
/// theirs live and were not seen for five seconds.
pub(super) unsafe fn on_their_half(player: u8, at: [f32; 2]) -> (f32, f32) {
    let (own, other) = (away(at, home(player)), away(at, home(if player < 6 { 6 } else { 1 })));
    let share = ((own / (own + other).max(1.0) - 0.5) / 0.12).clamp(0.0, 1.0);
    (share, if share > 0.0 { captain::unseen(red_side(player)) as f32 } else { 0.0 })
}
/// The anchor's place (3.1, 4.5, 6.5, 9.8): not on the point and not at the guards, but before them on the way the others come, in a bush when there is one.
pub(super) unsafe fn anchor(at: [f32; 2], theirs: &[[f32; 2]], their_home: [f32; 2], ahead: f32, bush: impl Fn([f32; 2]) -> Option<[f32; 2]>) -> [f32; 2] {
    let from = theirs.iter().copied().filter(|t| away(*t, at) < 40.0).min_by(|a, b| away(*a, at).total_cmp(&away(*b, at))).unwrap_or(their_home);
    let far = away(from, at).max(0.1);
    let step = |d: f32| [at[0] + (from[0] - at[0]) / far * d, at[1] + (from[1] - at[1]) / far * d];
    // nearer when there is a wall
    let stand = [ahead, ahead * 0.7, ahead * 0.4].iter().map(|d| step(*d)).find(|p| native(PASSABLE, &[point(*p)]) as u8 != 0).unwrap_or(at);
    bush(stand).filter(|b| away(*b, at) < ahead + 4.0).unwrap_or(stand)
}
/// The rearguard (4.2, 4.13, 9.13): the tank is the last to go. As long as a shooter or a healer of ours is no further from them than he, he stands between.
pub(super) unsafe fn rearguard(me: &Body, foes: &[Body], ours: &[Body]) -> Option<Next> {
    if !captain::is_tank(me.tag) || me.part < 0.35 { return None }
    let near = |b: &Body| foes.iter().map(|f| gap(b, f)).fold(f32::MAX, f32::min);
    let mine = near(me);
    let last = ours.iter().filter(|o| o.tag != me.tag && (o.reach >= LONG || o.heals) && gap(me, o) < 10.0).min_by(|a, b| near(a).total_cmp(&near(b)))?;
    if near(last) > mine + 1.0 || near(last) > 8.0 { return None }
    let foe = foes.iter().min_by(|a, b| gap(last, a).total_cmp(&gap(last, b)))?;
    let far = away(foe.at, last.at).max(0.1);
    let to = [last.at[0] + (foe.at[0] - last.at[0]) / far * 2.0, last.at[1] + (foe.at[1] - last.at[1]) / far * 2.0];
    Some(if away(me.at, to) < 1.0 { Next::Shoot(foe.tag) } else { Next::Go(to) })
}
/// Whom what holds is kept for: who is at our shooters and healer (4.3, 6.8), who is just casting what decides a fight (2.9); not their tank, whole and with
/// his own around him (4.1).
pub(super) unsafe fn hold_worth(me: &Body, foe: &Body, ours: &[Body], n: &Numbers) -> f32 {
    let mut worth = 0.0;
    if n.whom > 0.0 {
        if ours.iter().any(|o| o.tag != me.tag && (o.reach >= LONG || o.heals) && gap(o, foe) < foe.reach + 1.5) { worth += n.whom }
        else if captain::is_tank(foe.tag) && foe.part > 0.5 { worth -= n.whom }
    }
    if n.breaks > 0.0 {
        let doing = does(foe.tag);
        if !matches!(doing.as_str(), "" | "move" | "attack" | "stop" | "holdPosition" | "Mount" | "Hearthstone") && number(&field(ABILITIES, &doing, "Cost[0].Cooldown.TimeUse")) >= RARE { worth += n.breaks }
    }
    worth
}
/// Where the tank stands in a fight (6.1 to 6.3): between their nearest one and our shooters and healer, never further from these than a leap.
pub(super) fn front_stand(soft: &[&&Body], foes: &[Body]) -> Option<[f32; 2]> {
    if soft.is_empty() { return None }
    let n = soft.len() as f32;
    let middle = soft.iter().fold([0.0f32; 2], |c, o| [c[0] + o.at[0] / n, c[1] + o.at[1] / n]);
    let foe = foes.iter().min_by(|a, b| away(a.at, middle).total_cmp(&away(b.at, middle)))?;
    let far = away(foe.at, middle).max(0.1);
    let d = (far * 0.6).min(5.0);
    Some([middle[0] + (foe.at[0] - middle[0]) / far * d, middle[1] + (foe.at[1] - middle[1]) / far * d])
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
