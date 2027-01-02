//! What the replay itself tells about its match (tracker events), read once: deaths, minions nobody took the experience of, camps left alone.
//!
//! Where the rules come from:
//! - A death: the script's PlayerDeath (gamelib.galaxy:16959).
//! - Experience: some minions leave theirs on the ground as a unit ExperienceGlobeMinion of the other side, in the loop and at the place of
//!   their death; it goes after 6 s (behavior ExperienceGlobeTimedLife). One that has lived so long was not taken. Which minions do so, the
//!   match itself shows. In three matches of 950 globes every one lies at the place of such a death.
//! - A camp: JungleCampInit has its place, JungleCampCapture its end. What is born there again is what was born there before its first end.
//! - An event of the map: a stat event that is not one of the common scripts' (gamelib, supportlib, uilib and the camps' of mapmechanicslib).
use hots_formats::stormreplay::{EventStream, SchemaPolicy, StormReplay};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The hero of this player.
    Death { killers: Vec<u8> },
    /// So many of a wave's minions: lost and all there were.
    Experience { lane: String, lost: usize, of: usize },
    /// Its kind as the script names it, and how many loops it had stood free.
    Camp { kind: String, free: u32 },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub at: u32,
    /// 0: of a side, not of one hero.
    pub player: u8,
    /// 1 or 2; 0: it is about both.
    pub side: u8,
    pub place: [f32; 2],
    pub what: What,
}
#[derive(Clone, Debug, Default)]
pub struct Story {
    pub moments: Vec<Moment>,
    /// Loop, player, talent.
    pub talents: Vec<(u32, u8, String)>,
    pub map_events: Vec<(u32, String)>,
    pub gates: u32,
}

/// The common scripts' own: gamelib.galaxy, supportlib.galaxy, uilib.galaxy, StatEventCreate; LootWheelUsed and its like are named by a table there.
fn is_common(name: &str) -> bool {
    const NAMES: [&str; 14] = [
        "LevelUp", "PlayerSpawned", "TalentChosen", "GatesOpen", "PlayerDeath", "TownStructureDeath", "PeriodicXPBreakdown", "GameStart", "PlayerInit",
        "TownStructureInit", "JungleCampInit", "JungleCampCapture", "RegenGlobePickedUp", "EndOfGameUpVotesCollected",
    ];
    NAMES.contains(&name) || name.starts_with("EndOfGame") || (name.starts_with("Loot") && name.ends_with("Used"))
}
/// ExperienceGlobeTimedLife.Duration, 6 s.
const GLOBE_LIFE: u32 = 96;
/// libMapM_gv_bALJungleCampCaptureRadius + 5 (mapmechanicslib.galaxy:1710): within this a hero has taken part in taking a camp.
const CAMP_RADIUS: f32 = 8.0;
/// From a moment of the list the match is entered so long before it (sandbox-next.md, 2).
pub const BEFORE: u32 = 160;

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        _ => String::from_utf8_lossy(&value.as_array().into_iter().flatten().filter_map(|b| b.as_u64().map(|b| b as u8)).collect::<Vec<_>>()).into_owned(),
    }
}
struct Stat {
    name: String,
    values: Vec<(String, f64)>,
    texts: Vec<(String, String)>,
}
impl Stat {
    fn of(payload: &Value) -> Self {
        let pairs = |key: &str| payload[key].as_array().cloned().unwrap_or_default();
        let numbers = |key: &str, scale: f64| pairs(key).into_iter().map(move |pair| (text(&pair["m_key"]), pair["m_value"].as_i64().unwrap_or(0) as f64 / scale));
        Self {
            name: text(&payload["m_eventName"]),
            values: numbers("m_intData", 1.0).chain(numbers("m_fixedData", 4096.0)).collect(),
            texts: pairs("m_stringData").iter().map(|pair| (text(&pair["m_key"]), text(&pair["m_value"]))).collect(),
        }
    }
    fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = f64> + 'a {
        self.values.iter().filter(move |value| value.0 == key).map(|value| value.1)
    }
    fn number(&self, key: &str) -> f64 {
        self.all(key).next().unwrap_or(0.0)
    }
    fn place(&self) -> [f32; 2] {
        [self.number("PositionX") as f32, self.number("PositionY") as f32]
    }
}
#[derive(Clone)]
struct Born {
    at: u32,
    kind: String,
    player: u8,
    place: [f32; 2],
    /// When and where it went.
    gone: Option<(u32, [f32; 2])>,
}
fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
fn nearest<T: Copy>(place: [f32; 2], all: impl Iterator<Item = (T, [f32; 2])>) -> Option<(T, f32)> {
    all.map(|(what, at)| (what, far(at, place))).min_by(|a, b| a.1.total_cmp(&b.1))
}

pub fn read(replay: &Path) -> Result<Story, String> {
    let schema = crate::replay_passport::schema()?;
    let replay = StormReplay::open(replay, &schema, SchemaPolicy::CompatibilityProbe).map_err(|error| error.to_string())?;
    let (mut units, mut stats) = (HashMap::<u64, Vec<Born>>::new(), Vec::new());
    let mut end = 0;
    for event in replay.events(&schema, EventStream::Tracker).map_err(|error| error.to_string())? {
        let event = event.map_err(|error| error.to_string())?;
        let (at, payload) = (event.game_loop, &event.payload);
        end = end.max(at);
        let word = |key: &str| payload[key].as_i64().unwrap_or(0);
        let tag = (word("m_unitTagIndex") as u64) << 32 | word("m_unitTagRecycle") as u64;
        let place = [word("m_x") as f32, word("m_y") as f32];
        match event.name.rsplit('.').next().unwrap_or_default() {
            "SUnitBornEvent" | "SUnitInitEvent" => {
                let born = Born { at, kind: text(&payload["m_unitTypeName"]), player: word("m_controlPlayerId") as u8, place, gone: None };
                units.entry(tag).or_default().push(born);
            }
            "SUnitDiedEvent" => {
                if let Some(born) = units.get_mut(&tag).and_then(|born| born.last_mut()) {
                    born.gone = Some((at, place));
                }
            }
            "SStatGameEvent" => stats.push((at, Stat::of(payload))),
            _ => {}
        }
    }
    Ok(told(units.into_values().flatten().collect(), &stats, end))
}
const GLOBE: &str = "ExperienceGlobeMinion";

fn told(units: Vec<Born>, stats: &[(u32, Stat)], end: u32) -> Story {
    let mut story = Story::default();
    let named = |name: &'static str| stats.iter().filter(move |stat| stat.1.name == name);
    story.gates = named("GatesOpen").next().map_or(0, |stat| stat.0);
    for (at, stat) in stats {
        if stat.name == "TalentChosen" {
            let talent = stat.texts.iter().find(|text| text.0 == "PurchaseName").map(|text| text.1.clone()).unwrap_or_default();
            story.talents.push((*at, stat.number("PlayerID") as u8, talent));
        } else if !is_common(&stat.name) {
            story.map_events.push((*at, stat.name.clone()));
        }
    }
    for (at, death) in named("PlayerDeath") {
        let player = death.number("PlayerID") as u8;
        let what = What::Death { killers: death.all("KillingPlayer").map(|player| player as u8).filter(|player| *player != 0).collect() };
        story.moments.push(Moment { at: *at, player, side: if player <= 5 { 1 } else { 2 }, place: death.place(), what });
    }
    story.moments.extend(experience(&units, stats, end));
    story.moments.extend(camps(&units, stats, &story.map_events));
    story.moments.sort_by_key(|moment| moment.at);
    story
}

/// A lane's name by where it lies among the lanes of the map: the script numbers them (TownStructureInit, Lane), the map says which is above.
fn lanes(stats: &[(u32, Stat)]) -> Vec<(i32, String)> {
    let mut heights = BTreeMap::<i32, Vec<f32>>::new();
    for (_, town) in stats.iter().filter(|stat| stat.1.name == "TownStructureInit") {
        heights.entry(town.number("Lane") as i32).or_default().push(town.place()[1]);
    }
    let mut lanes: Vec<(i32, f32)> = heights.into_iter().map(|(lane, heights)| (lane, heights.iter().sum::<f32>() / heights.len() as f32)).collect();
    lanes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let names: &[&str] = match lanes.len() {
        2 => &["Верхняя линия", "Нижняя линия"],
        3 => &["Верхняя линия", "Средняя линия", "Нижняя линия"],
        _ => &["Линия"],
    };
    lanes.iter().enumerate().map(|(k, (lane, _))| (*lane, names.get(k).map_or_else(|| format!("Линия {}", k + 1), |name| (*name).to_owned()))).collect()
}

/// Which lane the minions born at a place go: the places of a side fall into groups, one behind the other a few steps apart, and each group
/// is a lane; they lie above one another as the lanes do. None when there are not as many groups as lanes.
fn starts(places: BTreeSet<(u8, i32, i32)>, lanes: &[(i32, String)]) -> HashMap<(u8, i32, i32), i32> {
    const STEP: f32 = 5.0; // within a group the places are 1 to 3.2 apart, two groups 9 and more
    let mut found = HashMap::new();
    for side in [11u8, 12] {
        let mut groups: Vec<Vec<(u8, i32, i32)>> = Vec::new();
        for place in places.iter().filter(|place| place.0 == side) {
            let at = |place: &(u8, i32, i32)| [place.1 as f32, place.2 as f32];
            let (near, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|group: &Vec<_>| group.iter().any(|other| far(at(other), at(place)) <= STEP));
            groups = rest;
            groups.push(near.into_iter().flatten().chain([*place]).collect());
        }
        if groups.len() != lanes.len() {
            continue;
        }
        groups.sort_by_key(|group| -(group.iter().map(|place| place.2).sum::<i32>() / group.len() as i32));
        for (group, lane) in groups.iter().zip(lanes) {
            found.extend(group.iter().map(|place| (*place, lane.0)));
        }
    }
    found
}
/// The waves of which more was lost than taken.
fn experience(units: &[Born], stats: &[(u32, Stat)], end: u32) -> Vec<Moment> {
    let names = lanes(stats);
    let is_globe = |unit: &Born| unit.kind == GLOBE && matches!(unit.player, 11 | 12);
    let troops = || units.iter().enumerate().filter(|(_, unit)| matches!(unit.player, 11 | 12) && !is_globe(unit));
    // a globe lies where a unit of the other side died in the same loop
    let mut dead = HashMap::<(u32, u8), Vec<usize>>::new();
    for (k, unit) in troops() {
        if let Some((at, _)) = unit.gone {
            dead.entry((at, unit.player)).or_default().push(k);
        }
    }
    let globes: Vec<(&Born, usize)> = units
        .iter()
        .filter(|unit| is_globe(unit))
        .filter_map(|globe| {
            let near = dead.get(&(globe.at, 23 - globe.player))?.iter().filter_map(|k| Some((*k, units[*k].gone?.1)));
            Some((globe, nearest(globe.place, near)?.0))
        })
        .collect();
    // the kinds of units that leave globes at all; a wave: their births on a side's lane that follow one another
    let kinds: BTreeSet<&str> = globes.iter().map(|(_, from)| units[*from].kind.as_str()).collect();
    let from = |unit: &Born| (unit.player, unit.place[0] as i32, unit.place[1] as i32);
    let starts = starts(troops().filter(|(_, unit)| kinds.contains(unit.kind.as_str())).map(|(_, unit)| from(unit)).collect(), &names);
    let lane_of = |unit: &Born| starts.get(&from(unit)).copied().unwrap_or(0);
    let mut births: Vec<(u8, i32, u32)> = troops().filter(|(_, unit)| kinds.contains(unit.kind.as_str())).map(|(_, unit)| (unit.player, lane_of(unit), unit.at)).collect();
    births.sort_unstable();
    let mut waves: Vec<(u8, i32, u32, u32, usize)> = Vec::new(); // side, lane, first and last birth, how many
    for (side, lane, at) in births {
        match waves.last_mut() {
            Some(wave) if (wave.0, wave.1) == (side, lane) && at <= wave.3 + APART => (wave.3, wave.4) = (at, wave.4 + 1),
            _ => waves.push((side, lane, at, at, 1)),
        }
    }
    let mut lost: BTreeMap<usize, Vec<(u32, [f32; 2])>> = BTreeMap::new();
    for (globe, from) in globes {
        if globe.gone.map_or(end, |gone| gone.0) < globe.at + GLOBE_LIFE {
            continue;
        }
        let from = &units[from];
        let lane = lane_of(from);
        if let Some(wave) = waves.iter().position(|wave| (wave.0, wave.1) == (from.player, lane) && (wave.2..=wave.3).contains(&from.at)) {
            lost.entry(wave).or_default().push((globe.at, globe.place));
        }
    }
    lost.into_iter()
        .filter(|(wave, lost)| lost.len() * 2 > waves[*wave].4)
        .map(|(wave, lost)| {
            let (side, lane, _, _, of) = waves[wave];
            let first = lost.iter().min_by_key(|lost| lost.0).copied().unwrap_or_default();
            let lane = names.iter().find(|name| name.0 == lane).map(|name| name.1.clone()).unwrap_or_else(|| "Линия".to_owned());
            Moment { at: first.0, player: 0, side: 13 - side, place: first.1, what: What::Experience { lane, lost: lost.len(), of } }
        })
        .collect()
}
/// Longer than between two minions of a wave, shorter than between two waves: in the matches these are 1 to 3 loops and 480 to 490.
const APART: u32 = 100;

/// Camps that stood free when an event of the map came; each time a camp stood free once.
fn camps(units: &[Born], stats: &[(u32, Stat)], events: &[(u32, String)]) -> Vec<Moment> {
    let all: Vec<(i32, [f32; 2])> = stats.iter().filter(|stat| stat.1.name == "JungleCampInit").map(|(_, camp)| (camp.number("CampID") as i32, camp.place())).collect();
    let cores: Vec<(u8, [f32; 2])> = units.iter().filter(|unit| unit.kind.starts_with("KingsCore") && matches!(unit.player, 11 | 12)).map(|core| (core.player - 10, core.place)).collect();
    let mut found = Vec::new();
    for (camp, place) in &all {
        let taken: Vec<(u32, String)> = stats
            .iter()
            .filter(|(_, stat)| stat.name == "JungleCampCapture" && stat.number("CampID") as i32 == *camp)
            .map(|(at, stat)| (*at, stat.texts.iter().find(|text| text.0 == "CampType").map(|text| text.1.clone()).unwrap_or_default()))
            .collect();
        let mut births: Vec<(u32, &str)> = units
            .iter()
            .filter(|unit| unit.player == 15 && nearest(unit.place, all.iter().copied()).is_some_and(|(nearest, far)| nearest == *camp && far <= CAMP_RADIUS))
            .map(|unit| (unit.at, unit.kind.as_str()))
            .collect();
        births.sort_unstable();
        let first = taken.first().map_or(u32::MAX, |taken| taken.0);
        let guards: Vec<&str> = births.iter().filter(|birth| birth.0 < first).map(|birth| birth.1).collect();
        let kind = taken.first().map(|taken| taken.1.clone()).unwrap_or_default();
        // whose it is: of the side whose core is nearer; as far from both it is nobody's
        let side = {
            let distance = |side: u8| cores.iter().filter(|core| core.0 == side).map(|core| far(core.1, *place)).fold(f32::MAX, f32::min);
            let (one, two) = (distance(1), distance(2));
            if (one - two).abs() <= CAMP_RADIUS { 0 } else if one < two { 1 } else { 2 }
        };
        let mut after = 0;
        for end in taken.iter().map(|taken| taken.0).chain(std::iter::once(u32::MAX)) {
            let since = births.iter().find(|birth| birth.0 >= after && guards.contains(&birth.1)).map(|birth| birth.0);
            if let Some(since) = since.filter(|since| *since < end) {
                if let Some((at, _)) = events.iter().find(|(at, _)| *at >= since + BEFORE && *at < end) {
                    found.push(Moment { at: *at, player: 0, side, place: *place, what: What::Camp { kind: kind.clone(), free: at - since } });
                }
            }
            after = end;
        }
    }
    found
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
