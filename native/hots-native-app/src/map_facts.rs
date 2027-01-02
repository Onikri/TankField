//! What the client knows of this moment, on the minimap that stands in a panel or a window of its own (engine_map.rs, engine_map_window.rs): the
//! heroes' ways of the last seconds with their life and their heroic ability, where the waves meet and which way they go, when a camp is there
//! again, the fight that goes on; and beside the map, when there is room, all of it as a table. The client puts it together once a picture
//! (`Facts`); `marks` makes lines and words of it in pixels, which either painter can draw: egui, and Direct2D in the map's own window.
use crate::ar::{fight, land};
use crate::cooldowns;
use crate::egui::{Color32, Pos2};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::ui::kit;
use std::collections::VecDeque;

/// The ways of the last seconds, in loops.
const WAY: f64 = 8.0 * 16.0;
/// A place of a way every so many loops.
const STEP: f64 = 3.0;
pub const BLUE: Color32 = Color32::from_rgb(92, 178, 255);
pub const RED: Color32 = Color32::from_rgb(255, 104, 112);
const GOLD: Color32 = Color32::from_rgb(255, 205, 92);
const FROST: Color32 = Color32::from_rgb(120, 220, 255);
const QUIET: Color32 = Color32::from_rgb(158, 168, 186);
pub const PLATE: Color32 = Color32::from_rgba_premultiplied(8, 11, 17, 205);
pub fn side(player: u8) -> Color32 {
    if player <= 5 { BLUE } else { RED }
}

/// What is shown of it, in the order of the switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ways,
    Heroes,
    Waves,
    Camps,
    Table,
}
pub const PARTS: [Part; 5] = [Part::Ways, Part::Heroes, Part::Waves, Part::Camps, Part::Table];
impl Part {
    pub fn meta(self) -> (&'static str, &'static str) {
        use egui_phosphor::regular as icons;
        match self {
            Self::Ways => (icons::PATH, "Пути героев за 8 секунд"),
            Self::Heroes => (icons::HEARTBEAT, "Здоровье и ульта"),
            Self::Waves => (icons::WAVES, "Волны и опыт на линиях"),
            Self::Camps => (icons::CAMPFIRE, "Таймеры лагерей"),
            Self::Table => (icons::SIDEBAR_SIMPLE, "Сводка рядом с картой"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Hero {
    pub player: u8,
    pub name: String,
    pub at: [f32; 2],
    pub alive: bool,
    /// 0 to 1.
    pub life: f32,
    /// The seconds till the heroic ability is there again, and of how many; None: he has none yet.
    pub heroic: Option<[f32; 2]>,
    /// The oldest place first.
    pub way: Vec<[f32; 2]>,
}
#[derive(Clone, Debug)]
pub struct Lane {
    pub name: String,
    pub at: [f32; 2],
    /// Which way the meeting place goes over the map, of the length 1; none: it stands.
    pub way: Option<[f32; 2]>,
    pub words: String,
    pub color: Color32,
    /// Of the two sides in the last minute: experience taken, and left on the ground.
    pub had: [[f32; 2]; 2],
}
#[derive(Clone, Debug)]
pub struct Camp {
    pub name: &'static str,
    pub at: [f32; 2],
    /// Seconds till it is there again and which part of the time has gone; None: it is there.
    pub comes: Option<(f32, f32)>,
    pub color: Color32,
}
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub shows: [bool; PARTS.len()],
    pub clock: String,
    /// The next event of the map, in seconds.
    pub goal: Option<f32>,
    pub heroes: Vec<Hero>,
    pub lanes: Vec<Lane>,
    pub camps: Vec<Camp>,
    pub fight: Option<(String, [f32; 2])>,
}
/// What is remembered from picture to picture.
#[derive(Default)]
pub struct Ways([VecDeque<(f64, [f32; 2])>; 11]);

pub fn facts(engine: &mut Engine, names: &[String], shows: [bool; PARTS.len()]) -> Facts {
    let seen = engine.seen();
    let now = engine.position().unwrap_or(0.0);
    let mut ways = std::mem::take(&mut engine.map.ways);
    let mut facts = Facts { shows, clock: engine.position().map_or(String::new(), |at| crate::engine_lessons::time(engine, at as u32)), ..Facts::default() };
    for player in 1..=10u8 {
        let Some(unit) = engine_ui::hero_of_player(engine, player).and_then(|tag| seen.units.iter().find(|unit| unit.tag == tag)) else { continue };
        let way = &mut ways.0[usize::from(player)];
        // the match was taken elsewhere, or he was
        if way.back().is_some_and(|last| now < last.0 || now - last.0 > 48.0 || (last.1[0] - unit.at[0]).hypot(last.1[1] - unit.at[1]) > 18.0) || !unit.alive {
            way.clear();
        }
        if unit.alive && way.back().is_none_or(|last| now - last.0 >= STEP) {
            way.push_back((now, unit.at));
        }
        while way.front().is_some_and(|first| now - first.0 > WAY) {
            way.pop_front();
        }
        let heroic = cooldowns::heroic(engine, player).map(|one| [if one.is_ready() { 0.0 } else { one.left }, one.whole]);
        facts.heroes.push(Hero {
            player,
            name: names.get(usize::from(player) - 1).cloned().unwrap_or_default(),
            at: unit.at,
            alive: unit.alive,
            life: if unit.alive && unit.life_max > 0.0 { (unit.life / unit.life_max).clamp(0.0, 1.0) } else { 0.0 },
            heroic,
            way: way.iter().map(|place| place.1).chain([unit.at]).collect(),
        });
    }
    engine.map.ways = ways;
    let Some(known) = engine.ar.fight.known.clone() else { return facts };
    let now = now as f32;
    if let Some(bout) = fight::going(&known, now, None) {
        let number = engine.ar.fight.listed().iter().position(|k| *k == bout);
        facts.fight = Some((number.map_or("Стычка".to_owned(), |k| format!("Бой {}", k + 1)), known.holo.bouts[bout].at));
    }
    let Some(land) = &known.holo.land else { return facts };
    facts.goal = land.goals.iter().filter(|_| land.begins).map(|at| (*at as f32 - now) / 16.0).find(|left| *left > 0.0);
    for (k, lane) in land.lanes.iter().enumerate() {
        let Some(wave) = land::wave(&known, land, k, now) else { continue };
        let way = land.meets(k, now - land::PACE as f32 * 16.0).filter(|_| wave.to != 0).and_then(|last| {
            let way = [wave.at[0] - last[0], wave.at[1] - last[1]];
            let long = way[0].hypot(way[1]);
            (long > 0.5).then(|| way.map(|part| part / long))
        });
        let had = [1u8, 2].map(|team| land.experience(team, Some(k as u8), now - land::LATELY, now));
        let color = if wave.frozen.is_some() { FROST } else { match wave.to { 1 => RED, 2 => BLUE, _ => Color32::from_rgb(214, 226, 244) } };
        facts.lanes.push(Lane { name: lane.name.clone(), at: wave.at, way, words: wave.brief(), color, had });
    }
    for camp in &land.camps {
        let name = land::kind(camp);
        if camp.stands(now) {
            facts.camps.push(Camp { name, at: camp.place, comes: None, color: GOLD });
        } else if let Some(left) = camp.comes(now) {
            let last = camp.last(now);
            let whole = last.map_or(left, |last| now + left - last.0 as f32).max(1.0);
            facts.camps.push(Camp { name, at: camp.place, comes: Some((left / 16.0, (1.0 - left / whole).clamp(0.0, 1.0))), color: last.map_or(QUIET, |last| if last.1 == 1 { BLUE } else { RED }) });
        }
    }
    facts
}

/// One thing to be drawn, in pixels.
#[derive(Clone, Debug)]
pub enum Mark {
    Line { points: Vec<[f32; 2]>, color: Color32, width: f32 },
    Disc { at: [f32; 2], radius: f32, color: Color32 },
    /// left, top, right, bottom; how round its corners are.
    Block { place: [f32; 4], round: f32, color: Color32 },
    /// `align`: which part of the word lies at `at`, 0 to 1 across and down. `plate`: on a dark ground.
    Word { at: [f32; 2], align: [f32; 2], text: String, size: f32, bold: bool, color: Color32, plate: bool },
    /// The hero's round picture.
    Face { at: [f32; 2], radius: f32, player: u8, dim: bool },
}
/// Part of a circle, from the top on and with the clock.
fn arc(at: [f32; 2], radius: f32, part: f32, color: Color32, width: f32) -> Mark {
    let count = (32.0 * part).ceil().max(1.0) as usize;
    let points = (0..=count).map(|k| {
        let (sin, cos) = (k as f32 / count as f32 * part * std::f32::consts::TAU).sin_cos();
        [at[0] + sin * radius, at[1] - cos * radius]
    });
    Mark::Line { points: points.collect(), color, width }
}
/// Green when whole, red when nearly gone.
fn of_life(life: f32) -> Color32 {
    kit::mix(Color32::from_rgb(255, 92, 92), Color32::from_rgb(92, 220, 130), (life * 1.6 - 0.3).clamp(0.0, 1.0))
}
fn thousands(value: f32) -> String {
    if value >= 1000.0 { format!("{:.1}к", value / 1000.0).replace('.', ",") } else { format!("{value:.0}") }
}

/// How wide the table beside the map is at the scale 1.
const TABLE: f32 = 268.0;
/// The map's place in what there is, as large as its sides allow, and the table's, when it is wanted and there is room.
pub fn places([left, top, right, bottom]: [f32; 4], sides: [f32; 2], scale: f32, table: bool) -> ([f32; 4], Option<[f32; 4]>) {
    let (wide, high) = (right - left, bottom - top);
    let of = |wide: f32| (wide / sides[0]).min(high / sides[1]);
    // beside a map that is not made much smaller by it
    let beside = table && high >= 330.0 * scale && of(wide - TABLE * scale) >= of(wide) * 0.8 && of(wide - TABLE * scale) * sides[0] >= 260.0 * scale;
    let fits = if beside { of(wide - TABLE * scale) } else { of(wide) };
    let size = [(sides[0] * fits).round(), (sides[1] * fits).round()];
    let y = (top + (high - size[1]) / 2.0).floor();
    if beside {
        let x = left + ((wide - size[0] - TABLE * 1.35 * scale) / 2.0).max(0.0).floor();
        let from = x + size[0];
        ([x, y, x + size[0], y + size[1]], Some([from, top, right.min(from + TABLE * 1.35 * scale), bottom]))
    } else {
        let x = left + ((wide - size[0]) / 2.0).floor();
        ([x, y, x + size[0], y + size[1]], None)
    }
}

/// All of it. `map`: the map's place, `pixel`: where a place of the world lies, `scale`: of the screen, `table`: the place beside the map.
pub fn marks(facts: &Facts, map: [f32; 4], pixel: impl Fn([f32; 2]) -> [f32; 2], scale: f32, table: Option<[f32; 4]>) -> Vec<Mark> {
    let shows = |part: Part| facts.shows[part as usize];
    let high = (map[3] - map[1]) / scale;
    let unit = scale * (high / 620.0).clamp(0.62, 1.4);
    // on a small map numbers alone, on a very small one hardly those
    let (numbers, words) = (high >= 230.0, high >= 430.0);
    let mut out = Vec::new();
    let mut taken: Vec<[f32; 4]> = Vec::new();
    let mut word = |out: &mut Vec<Mark>, at: [f32; 2], text: String, size: f32, color: Color32| {
        let lines = text.lines().count().max(1) as f32;
        let half = text.lines().map(|line| line.chars().count()).max().unwrap_or(0) as f32 * size * 0.29 + 6.0 * unit;
        let tall = lines * size * 1.32 + 5.0 * unit;
        let x = at[0].clamp(map[0] + half, (map[2] - half).max(map[0] + half));
        let mut y = at[1];
        // under those that are there already
        for _ in 0..8 {
            let Some(other) = taken.iter().find(|other| x - half < other[2] && x + half > other[0] && y < other[3] && y + tall > other[1]) else { break };
            y = other[3] + 1.0;
        }
        let y = y.min(map[3] - tall);
        taken.push([x - half, y, x + half, y + tall]);
        out.push(Mark::Word { at: [x, y], align: [0.5, 0.0], text, size, bold: true, color, plate: true });
    };
    if let Some((name, at)) = &facts.fight {
        let at = pixel(*at);
        out.push(arc(at, 30.0 * unit, 1.0, Color32::from_rgba_unmultiplied(255, 170, 80, 210), 1.6 * unit));
        out.push(Mark::Disc { at, radius: 30.0 * unit, color: Color32::from_rgba_unmultiplied(255, 150, 60, 26) });
        if numbers {
            word(&mut out, [at[0], at[1] - 50.0 * unit], name.clone(), 12.0 * unit, Color32::from_rgb(255, 190, 110));
        }
    }
    if shows(Part::Ways) {
        for hero in facts.heroes.iter().filter(|hero| hero.alive && hero.way.len() > 1) {
            let points: Vec<[f32; 2]> = hero.way.iter().map(|at| pixel(*at)).collect();
            // the older the paler, in four pieces
            for (k, piece) in points.windows(2).enumerate() {
                let alpha = 30.0 + 200.0 * (k + 1) as f32 / points.len() as f32;
                out.push(Mark::Line { points: piece.to_vec(), color: kit::with_alpha(side(hero.player), alpha / 255.0), width: 2.0 * unit });
            }
        }
    }
    if shows(Part::Camps) {
        for camp in &facts.camps {
            let at = pixel(camp.at);
            match camp.comes {
                None => out.push(arc(at, 12.0 * unit, 1.0, GOLD, 2.0 * unit)),
                Some((left, part)) => {
                    out.push(arc(at, 12.0 * unit, 1.0, Color32::from_black_alpha(150), 4.0 * unit));
                    out.push(arc(at, 12.0 * unit, part.max(0.02), camp.color, 2.4 * unit));
                    if numbers {
                        word(&mut out, [at[0], at[1] + 14.0 * unit], land::clock(left), 12.0 * unit, camp.color);
                    }
                }
            }
        }
    }
    if shows(Part::Waves) {
        for lane in &facts.lanes {
            let at = pixel(lane.at);
            out.push(Mark::Disc { at, radius: 7.5 * unit, color: Color32::from_black_alpha(150) });
            out.push(Mark::Disc { at, radius: 4.0 * unit, color: lane.color });
            out.push(arc(at, 7.5 * unit, 1.0, lane.color, 1.6 * unit));
            if let Some(way) = lane.way {
                // over the map its y goes up
                let on = |along: f32, across: f32| [at[0] + (way[0] * along - way[1] * across) * unit, at[1] - (way[1] * along + way[0] * across) * unit];
                out.push(Mark::Line { points: vec![on(9.0, 0.0), on(27.0, 0.0)], color: lane.color, width: 2.6 * unit });
                out.push(Mark::Line { points: vec![on(20.0, 6.0), on(28.0, 0.0), on(20.0, -6.0)], color: lane.color, width: 2.6 * unit });
            }
            if words {
                word(&mut out, [at[0], at[1] + 11.0 * unit], lane.words.clone(), 11.5 * unit, lane.color);
            }
        }
    }
    if shows(Part::Heroes) {
        for hero in facts.heroes.iter().filter(|hero| hero.alive) {
            let at = pixel(hero.at);
            out.push(arc(at, 13.5 * unit, 1.0, Color32::from_black_alpha(170), 4.2 * unit));
            out.push(arc(at, 13.5 * unit, hero.life.max(0.02), of_life(hero.life), 2.6 * unit));
            if let Some([left, _]) = hero.heroic {
                let spot = [at[0] + 10.5 * unit, at[1] - 10.5 * unit];
                out.push(Mark::Disc { at: spot, radius: 6.2 * unit, color: Color32::from_rgb(10, 12, 18) });
                out.push(Mark::Disc { at: spot, radius: 5.0 * unit, color: if left <= 0.0 { GOLD } else { Color32::from_gray(78) } });
                if numbers && left > 0.0 {
                    out.push(Mark::Word { at: spot, align: [0.5, 0.5], text: format!("{:.0}", left.ceil()), size: 8.5 * unit, bold: true, color: Color32::WHITE, plate: false });
                }
            }
        }
    }
    match table {
        Some(place) => self::table(facts, place, scale, &mut out),
        None => if let Some(left) = facts.goal.filter(|left| words && *left < 90.0) {
            word(&mut out, [(map[0] + map[2]) / 2.0, map[1] + 6.0 * unit], format!("Событие карты через {}", land::clock(left)), 12.5 * unit, GOLD);
        }
    }
    out
}

fn table(facts: &Facts, [left, top, right, bottom]: [f32; 4], scale: f32, out: &mut Vec<Mark>) {
    const HEAD: f32 = 52.0;
    const ROW: f32 = 31.0;
    const LANE: f32 = 45.0;
    const CAMP: f32 = 19.0;
    // the camps that come next, the soonest first
    let mut camps: Vec<&Camp> = facts.camps.iter().collect();
    camps.sort_by(|a, b| a.comes.map_or(0.0, |comes| comes.0).total_cmp(&b.comes.map_or(0.0, |comes| comes.0)));
    let shows = |part: Part| facts.shows[part as usize];
    let lanes: &[Lane] = if shows(Part::Waves) { &facts.lanes } else { &[] };
    if !shows(Part::Camps) {
        camps.clear();
    }
    let heroes = HEAD + ROW * facts.heroes.len() as f32 + 12.0;
    let mut whole = heroes + if lanes.is_empty() { 0.0 } else { 24.0 + LANE * lanes.len() as f32 };
    // what has no room any more is left out: the camps are on the map as well
    let room = (bottom - top) / scale - 16.0;
    let fitting = ((room / 0.72 - whole - 26.0) / CAMP).floor().max(0.0) as usize;
    camps.truncate(fitting);
    whole += if camps.is_empty() { 0.0 } else { 26.0 + CAMP * camps.len() as f32 };
    let u = scale * (room / whole).clamp(0.6, 1.3).min((right - left) / scale / TABLE);
    let (x, end) = (left + 14.0 * scale, right - 12.0 * scale);
    let mut y = top + 8.0 * scale;
    let mut say = |out: &mut Vec<Mark>, at: [f32; 2], align: f32, text: String, size: f32, bold: bool, color: Color32| {
        out.push(Mark::Word { at, align: [align, 0.5], text, size: size * u, bold, color, plate: false });
    };
    out.push(Mark::Block { place: [left + 4.0 * scale, top, right, bottom], round: 0.0, color: Color32::from_rgb(17, 20, 28) });
    say(out, [x, y + 18.0 * u], 0.0, facts.clock.clone(), 24.0, true, Color32::WHITE);
    if let Some(goal) = facts.goal {
        say(out, [end, y + 11.0 * u], 1.0, "Событие карты".to_owned(), 11.0, false, QUIET);
        say(out, [end, y + 27.0 * u], 1.0, land::clock(goal), 15.0, true, GOLD);
    } else if let Some((name, _)) = &facts.fight {
        say(out, [end, y + 18.0 * u], 1.0, name.clone(), 14.0, true, Color32::from_rgb(255, 190, 110));
    }
    y += HEAD * u;
    for (k, hero) in facts.heroes.iter().enumerate() {
        if k > 0 && hero.player == 6 {
            y += 8.0 * u;
        }
        let middle = y + ROW * u / 2.0;
        out.push(Mark::Block { place: [x - 6.0 * u, y + 1.5 * u, end + 4.0 * u, y + (ROW - 1.5) * u], round: 5.0 * u, color: Color32::from_rgb(26, 31, 42) });
        out.push(Mark::Block { place: [x - 6.0 * u, y + 6.0 * u, x - 3.5 * u, y + (ROW - 6.0) * u], round: 1.0 * u, color: side(hero.player) });
        out.push(Mark::Face { at: [x + 11.0 * u, middle], radius: 11.0 * u, player: hero.player, dim: !hero.alive });
        let name = x + 28.0 * u;
        say(out, [name, middle - 5.5 * u], 0.0, hero.name.clone(), 12.0, true, if hero.alive { Color32::from_rgb(232, 237, 245) } else { QUIET });
        let track = [name, middle + 5.0 * u, end - 40.0 * u, middle + 9.0 * u];
        if hero.alive {
            out.push(Mark::Block { place: track, round: 2.0 * u, color: Color32::from_rgb(48, 55, 70) });
            out.push(Mark::Block { place: [track[0], track[1], track[0] + (track[2] - track[0]) * hero.life.max(0.02), track[3]], round: 2.0 * u, color: of_life(hero.life) });
        } else {
            say(out, [name, middle + 7.0 * u], 0.0, "Погиб".to_owned(), 10.5, false, RED);
        }
        let at = [end - 14.0 * u, middle];
        if let Some([left, whole]) = hero.heroic {
            let ready = left <= 0.0;
            out.push(Mark::Disc { at, radius: 10.5 * u, color: if ready { Color32::from_rgb(92, 70, 20) } else { Color32::from_rgb(40, 45, 58) } });
            out.push(arc(at, 10.5 * u, if ready || whole <= 0.0 { 1.0 } else { (1.0 - left / whole).clamp(0.02, 1.0) }, if ready { GOLD } else { QUIET }, 1.8 * u));
            let text = if ready { "R".to_owned() } else { format!("{:.0}", left.ceil()) };
            say(out, at, 0.5, text, 11.0, true, if ready { GOLD } else { Color32::WHITE });
        }
        y += ROW * u;
    }
    y += 4.0 * u;
    if !lanes.is_empty() {
        say(out, [x, y + 12.0 * u], 0.0, "Линии".to_owned(), 12.5, true, Color32::WHITE);
        say(out, [end, y + 12.0 * u], 1.0, "опыт за минуту".to_owned(), 10.5, false, QUIET);
        y += 24.0 * u;
        for lane in lanes {
            say(out, [x, y + 8.0 * u], 0.0, lane.name.clone(), 11.5, true, Color32::from_rgb(232, 237, 245));
            say(out, [end, y + 8.0 * u], 1.0, lane.words.replace('\n', " · "), 11.0, false, lane.color);
            for (k, [taken, lost]) in lane.had.into_iter().enumerate() {
                // each side has half of the row: taken in its color, what it left behind pale
                let half = (end - x) / 2.0 - 4.0 * u;
                let from = if k == 0 { x } else { end - half };
                let all = (taken + lost).max(1.0);
                let color = if k == 0 { BLUE } else { RED };
                let line = [y + 18.0 * u, y + 22.0 * u];
                out.push(Mark::Block { place: [from, line[0], from + half, line[1]], round: 2.0 * u, color: kit::with_alpha(color, 0.25) });
                if taken > 0.0 {
                    out.push(Mark::Block { place: [from, line[0], from + half * taken / all, line[1]], round: 2.0 * u, color });
                }
                let text = if taken + lost <= 0.0 { "нет".to_owned() } else if lost > 0.0 { format!("{} · потеря {}", thousands(taken), thousands(lost)) } else { thousands(taken) };
                say(out, [from, y + 31.0 * u], 0.0, text, 10.0, false, QUIET);
            }
            y += LANE * u;
        }
    }
    if !camps.is_empty() {
        say(out, [x, y + 12.0 * u], 0.0, "Лагеря".to_owned(), 12.5, true, Color32::WHITE);
        y += 24.0 * u;
        for camp in camps {
            say(out, [x, y + CAMP * u / 2.0], 0.0, camp.name.to_owned(), 11.0, false, Color32::from_rgb(210, 217, 228));
            let text = camp.comes.map_or("можно брать".to_owned(), |(left, _)| land::clock(left));
            say(out, [end, y + CAMP * u / 2.0], 1.0, text, 11.5, true, camp.color);
            y += CAMP * u;
        }
    }
}

/// With egui, in points.
pub fn paint(painter: &crate::egui::Painter, marks: Vec<Mark>, faces: &[Option<crate::egui::TextureId>]) {
    use crate::egui::{Align2, FontId, Rect, Shape, Stroke, Vec2};
    for mark in marks {
        match mark {
            Mark::Line { points, color, width } => {
                painter.add(Shape::line(points.into_iter().map(Pos2::from).collect(), Stroke::new(width, color)));
            }
            Mark::Disc { at, radius, color } => {
                painter.circle_filled(at.into(), radius, color);
            }
            Mark::Block { place: [left, top, right, bottom], round, color } => {
                painter.rect_filled(Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom)), round, color);
            }
            Mark::Word { at, align, text, size, bold, color, plate } => {
                let font = if bold { FontId::new(size, crate::theme::semibold()) } else { FontId::proportional(size) };
                let mut job = crate::egui::text::LayoutJob::simple(text, font, color, f32::INFINITY);
                job.halign = if align[0] == 0.5 { crate::egui::Align::Center } else { crate::egui::Align::Min };
                let galley = painter.layout_job(job);
                let from = Pos2::new(at[0] - galley.size().x * align[0], at[1] - galley.size().y * align[1]);
                if plate {
                    painter.rect_filled(Rect::from_min_size(from, galley.size()).expand2(Vec2::new(5.0, 1.5)), 4.0, PLATE);
                }
                // a centred text is laid out about its middle
                let from = if align[0] == 0.5 { Align2::CENTER_TOP.pos_in_rect(&Rect::from_min_size(from, galley.size())) } else { from };
                painter.galley(from, galley, color);
            }
            Mark::Face { at, radius, player, dim } => {
                let place = Rect::from_center_size(at.into(), Vec2::splat(radius * 2.0));
                painter.circle_filled(at.into(), radius, Color32::from_rgb(10, 12, 18));
                if let Some(face) = faces.get(usize::from(player) - 1).copied().flatten() {
                    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    let tint = if dim { Color32::from_gray(90) } else { Color32::WHITE };
                    painter.add(crate::egui::epaint::RectShape::filled(place, radius, tint).with_texture(face, whole));
                }
                painter.circle_stroke(at.into(), radius, Stroke::new(1.4, side(player)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_table_stands_beside_a_map_that_stays_large() {
        let (map, table) = places([0.0, 0.0, 1180.0, 760.0], [1000.0, 900.0], 1.0, true);
        let table = table.expect("there is room");
        assert_eq!(map[3] - map[1], 760.0);
        assert!(table[0] >= map[2] && table[2] <= 1180.0 && table[2] - table[0] >= TABLE);
        assert!(places([0.0, 0.0, 480.0, 420.0], [1000.0, 900.0], 1.0, true).1.is_none());
        assert!(places([0.0, 0.0, 1180.0, 760.0], [1000.0, 900.0], 1.0, false).1.is_none());
    }
    #[test]
    fn all_of_it_stays_in_its_place() {
        let heroes = (1..=10).map(|player| Hero { player, name: "Ауриэль".into(), at: [50.0, 50.0], alive: player != 3, life: 0.5, heroic: Some([player as f32 - 1.0, 60.0]), way: vec![[40.0, 40.0], [50.0, 50.0]] }).collect();
        let lane = |k: usize| Lane { name: format!("Линия {k}"), at: [50.0, 50.0], way: Some([1.0, 0.0]), words: "к синим\n0,5 кл/с".into(), color: BLUE, had: [[1200.0, 100.0], [0.0, 0.0]] };
        let camps = (0..14).map(|k| Camp { name: "Осадный лагерь", at: [k as f32 * 7.0, 50.0], comes: (k > 2).then_some((k as f32 * 9.0, 0.5)), color: GOLD }).collect();
        let facts = Facts { shows: [true; PARTS.len()], clock: "12:34".into(), goal: Some(33.0), heroes, lanes: (0..3).map(lane).collect(), camps, fight: Some(("Бой 3".into(), [50.0, 50.0])) };
        for size in [[620.0, 500.0], [900.0, 420.0], [1180.0, 760.0], [2400.0, 1400.0]] {
            for scale in [1.0, 1.5] {
                let room = [0.0, 0.0, size[0] * scale, size[1] * scale];
                let (map, table) = places(room, [1000.0, 900.0], scale, true);
                let pixel = |at: [f32; 2]| [map[0] + at[0] / 100.0 * (map[2] - map[0]), map[3] - at[1] / 100.0 * (map[3] - map[1])];
                let Some(table) = table else { continue };
                for mark in marks(&facts, map, pixel, scale, Some(table)) {
                    let y = match &mark {
                        Mark::Line { points, .. } => points.iter().map(|point| point[1]).fold(0.0, f32::max),
                        Mark::Disc { at, .. } | Mark::Word { at, .. } | Mark::Face { at, .. } => at[1],
                        Mark::Block { place, .. } => place[3],
                    };
                    assert!(y <= room[3] + 1.0, "{size:?} {scale}: {mark:?}");
                }
            }
        }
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
