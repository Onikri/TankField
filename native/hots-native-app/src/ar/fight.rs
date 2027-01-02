//! What the analysis knows of this moment of the match, over the match: who holds the line and how far they stand from each other, whom a side
//! hits, which buttons went where, who came from where, who fell and why; and of the whole match the mistakes, the ways, the reach of the
//! buildings. It comes from the match's analysis (native/replay-analytics, holo.rs), by loops, and is bound to the units as they stand in the
//! picture. Without an analysis, and in the sandbox, there is still what can be seen now: the roles, the distances and the shape of a side.
use super::figure::{far, half_of, rgba, told, Units, COLORS};
use super::{ring_at, Layer, View};
use crate::egui::{self, Color32};
use crate::engine_lessons::data::{self, UNITS};
use crate::engine_ui::{self, HEROES};
use crate::engine_view::Engine;
use hots_play::play::ar::{Form, Pattern, Place, Shape};
use hots_play::play::live::Command;
use hots_play::play::surface::look::{Answer, Ask};
use hots_play::play::surface::Shared;
use replay_analytics::holo::{self, Bout, Cast, Holo, Way};
use replay_analytics::report::Report;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The layers, in the order of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Roles,
    Tracers,
    Hull,
    Focus,
    Casts,
    Dives,
    Falls,
    Holds,
    Mistakes,
    Trails,
    Towers,
    Weapons,
    Sight,
    Lost,
    Waves,
    Camps,
    Ready,
}
pub const PARTS: [Part; 17] = [Part::Roles, Part::Tracers, Part::Hull, Part::Focus, Part::Casts, Part::Dives, Part::Falls, Part::Holds, Part::Mistakes, Part::Trails, Part::Towers, Part::Weapons, Part::Sight, Part::Lost, Part::Waves, Part::Camps, Part::Ready];
impl Part {
    /// It can be told without an analysis.
    pub fn is_live(self) -> bool {
        matches!(self, Self::Roles | Self::Tracers | Self::Hull | Self::Ready)
    }
}
/// One's own switches: another match keeps them.
#[derive(Clone, Copy, Debug)]
pub struct Wishes {
    pub on: [bool; PARTS.len()],
    /// The panel is only its head.
    pub small: bool,
    /// The small fights as well.
    pub all: bool,
}
impl Default for Wishes {
    fn default() -> Self {
        Self { on: PARTS.map(|part| matches!(part, Part::Roles | Part::Focus | Part::Casts | Part::Dives | Part::Falls | Part::Holds)), small: false, all: false }
    }
}
pub struct Known {
    pub holo: Holo,
    pub report: Report,
}
pub struct Overlay {
    pub open: bool,
    pub wishes: Wishes,
    /// A bit for each player whose things alone are shown; 0: everybody's.
    pub chosen: u16,
    /// The hidden ones (hide.rs), taken over for every picture: nothing is told of them, and of the others' effects nothing.
    hidden: [u16; 2],
    /// Of which replay `known` is.
    of: PathBuf,
    pub known: Option<Arc<Known>>,
    /// The match is gone through once more, for what an earlier analysis did not know yet.
    pub renews: bool,
    coming: Option<Receiver<Known>>,
    looked: Option<Instant>,
    /// The abilities' names by unit and ability, the heroes' roles by unit: of the game's data.
    names: HashMap<(String, String), String>,
    roles: HashMap<String, String>,
    words: Option<Receiver<Words>>,
    asked: bool,
    /// Where the panel has its place.
    pub room: egui::Rect,
    /// The fight one has gone to, and the way there.
    pub bout: Option<usize>,
    wish: Option<Wish>,
    /// The camera goes with this fight, from this place on, until one moves it oneself.
    led: Option<(usize, [f32; 2])>,
}
struct Wish {
    at: u32,
    place: Option<[f32; 2]>,
    plays: bool,
    sought: crate::engine_lessons::Sought,
    since: Instant,
}
impl Default for Overlay {
    fn default() -> Self {
        Self {
            open: false, wishes: Wishes::default(), chosen: 0, hidden: [0; 2], of: PathBuf::new(), known: None, renews: false, coming: None, looked: None, names: HashMap::new(), roles: HashMap::new(), words: None, asked: false,
            room: egui::Rect::NOTHING, bout: None, wish: None, led: None,
        }
    }
}
type Words = (HashMap<(String, String), String>, HashMap<String, String>);

impl Overlay {
    pub fn has(&self, part: Part) -> bool {
        self.wishes.on[part as usize]
    }
    fn shows(&self, player: u8) -> bool {
        !self.hides(player) && (self.chosen == 0 || self.chosen >> player & 1 == 1)
    }
    fn hides(&self, player: u8) -> bool {
        self.hidden[0] >> player & 1 == 1
    }
    /// Another match: what one has switched on stays on.
    pub fn anew(&self) -> Self {
        Self { open: self.open, wishes: self.wishes, ..Self::default() }
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "known": self.known.as_ref().map(|known| known.holo.bouts.len()), "names": self.names.len(), "roles": self.roles.len(), "chosen": self.chosen, "bout": self.bout, "way": self.wish.is_some(),
            "on": PARTS.iter().filter(|part| self.has(**part)).map(|part| format!("{part:?}")).collect::<Vec<_>>(),
        })
    }
    /// Of the fight that goes on now, or that one has gone to: what each of the ten has dealt.
    pub fn bout_now(&self, now: f32) -> Option<Vec<f64>> {
        let known = self.known.as_ref()?;
        let number = going(known, now, None).or(self.bout)?;
        Some(known.holo.bouts.get(number)?.dealt.to_vec())
    }
    /// Read again what the analysis has kept.
    pub fn read_again(&mut self) {
        (self.known, self.looked, self.renews) = (None, None, false);
    }
    /// An ability's name in the game's language.
    pub fn name_of(&self, unit: &str, ability: &str) -> Option<String> {
        self.names.get(&(unit.to_owned(), ability.to_owned())).cloned()
    }
    /// The match goes to a fight now.
    pub fn is_on_its_way(&self) -> bool {
        self.wish.is_some()
    }
    /// The numbers of the fights that are to be gone through.
    pub fn listed(&self) -> Vec<usize> {
        let Some(known) = &self.known else { return Vec::new() };
        (0..known.holo.bouts.len()).filter(|k| self.wishes.all || known.holo.bouts[*k].large).collect()
    }
}

/// Seconds a fight is shown before its first blow and after its last.
const BEFORE: u32 = 3 * 16;
const AFTER: u32 = 4 * 16;
pub(super) fn since(at: u32, now: f32) -> f32 {
    (now - at as f32) / 16.0
}
/// It comes within `soon` seconds, stays, and goes during the last one of `long`.
pub(super) fn fading(age: f32, soon: f32, long: f32) -> f32 {
    if age < -soon || age > long { 0.0 } else { ((age + soon) / 0.25).min((long - age) / 0.8).clamp(0.0, 1.0) }
}

/// Reads what the analysis has kept of the open recording, and the names from the game's data.
fn follow(engine: &mut Engine) {
    let replay = if engine.lessons.match_.recording { engine.lessons.match_.replay.clone() } else { PathBuf::new() };
    let overlay = &mut engine.ar.fight;
    if overlay.of != replay {
        *overlay = Overlay { of: replay.clone(), ..overlay.anew() };
        engine.ar.hidden.all_back(); // other heroes
    }
    if !overlay.open && replay.as_os_str().is_empty() && !engine.map.tells() {
        return;
    }
    if overlay.known.is_none() && overlay.coming.is_none() && replay.file_stem().is_some() && overlay.looked.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
        overlay.looked = Some(Instant::now());
        let name = replay.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if crate::analysis::run::holo_of(&name).is_file() {
            let (to, from) = channel();
            overlay.coming = Some(from);
            std::thread::spawn(move || {
                let read = |file: PathBuf| std::fs::read(file).ok();
                let holo = read(crate::analysis::run::holo_of(&name)).and_then(|text| serde_json::from_slice::<Holo>(&text).ok());
                let report = read(crate::analysis::run::report_of(&name)).and_then(|text| serde_json::from_slice::<Report>(&text).ok());
                if let (Some(holo), Some(report)) = (holo.filter(|holo| holo.version == holo::VERSION), report) {
                    let _ = to.send(Known { holo, report });
                }
            });
        }
    }
    if let Some(from) = &overlay.coming {
        match from.try_recv() {
            Ok(known) => (overlay.known, overlay.coming, overlay.asked) = (Some(Arc::new(known)), None, false),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => overlay.coming = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }
    if let Some(words) = overlay.words.as_ref().and_then(|from| from.try_recv().ok()) {
        (overlay.names, overlay.roles, overlay.words) = (words.0, words.1, None);
    }
    if !overlay.asked && overlay.coming.is_none() && overlay.words.is_none() && engine.tactics.knows_the_heroes() {
        let seen = engine.seen();
        let mut kinds: Vec<String> = (1..=10u8).filter_map(|player| engine_ui::hero_of_player(engine, player)).filter_map(|tag| seen.units.iter().find(|unit| unit.tag == tag)).filter_map(|unit| seen.kinds.get(&unit.kind).cloned()).collect();
        // without an analysis only who is there is known; the rest comes when they all are
        if let Some(known) = &engine.ar.fight.known {
            kinds = known.holo.people.iter().map(|one| one.unit.clone()).collect();
        }
        kinds.sort_unstable();
        kinds.dedup();
        if !kinds.is_empty() {
            let heroes: Vec<(String, String)> = kinds.iter().filter_map(|kind| Some((kind.clone(), engine.tactics.hero_of(Some(kind))?.clone()))).collect();
            engine.ar.fight.asked = true;
            engine.ar.fight.words = Some(engine_ui::in_the_background(engine, move |shared| words_of(shared, heroes)));
        }
    }
    if let Some(mut wish) = engine.ar.fight.wish.take() {
        // whoever lets the match run meanwhile has thought better of it
        if engine.playing && engine.seeking.is_none() && wish.since.elapsed() > Duration::from_secs(1) {
            return;
        }
        if crate::engine_lessons::show_moment(engine, wish.at, wish.place, None, &mut wish.sought) {
            if wish.plays {
                engine.send(Command::Play);
            }
            engine.ar.fight.led = engine.ar.fight.bout.zip(wish.place).filter(|_| wish.plays);
        } else {
            engine.ar.fight.wish = Some(wish);
        }
    }
}
fn words_of(shared: &Shared, heroes: Vec<(String, String)>) -> Option<Words> {
    const LAYOUT: &str = "CardLayouts[0].LayoutButtons";
    let text = |answer: Answer| match answer { Answer::Text(text) => text, Answer::Number(number) => number.to_string(), _ => String::new() };
    let all = |asks: Vec<Ask>| -> Option<Vec<String>> { Some(data::all(shared, asks)?.into_iter().map(text).collect()) };
    let told = all(heroes.iter().flat_map(|(unit, hero)| [Ask::Field(HEROES, hero.clone(), "ExpandedRole".into()), Ask::Count(UNITS, unit.clone(), LAYOUT.into())]).collect())?;
    let roles = heroes.iter().zip(told.chunks_exact(2)).map(|((unit, _), told)| (unit.clone(), told[0].clone())).collect();
    let buttons: Vec<(&String, usize)> = heroes.iter().zip(told.chunks_exact(2)).flat_map(|((unit, _), told)| (0..told[1].parse().unwrap_or(0)).map(move |k| (unit, k))).collect();
    let parts = all(buttons.iter().flat_map(|(unit, k)| ["AbilCmd", "Face"].map(|part| Ask::Field(UNITS, (*unit).clone(), format!("{LAYOUT}[{k}].{part}")))).collect())?;
    let names = all(parts.chunks_exact(2).map(|part| Ask::Text(format!("Button/Name/{}", part[1]))).collect())?;
    let mut by_ability = HashMap::new();
    for (((unit, _), part), name) in buttons.iter().zip(parts.chunks_exact(2)).zip(names) {
        let ability = part[0].split(',').next().unwrap_or_default();
        if !ability.is_empty() && !name.is_empty() {
            by_ability.entry(((*unit).clone(), ability.to_owned())).or_insert(name);
        }
    }
    Some((by_ability, roles))
}
/// To a fight of the recording, three seconds before it; there the match stands, or goes on.
pub fn go_to(engine: &mut Engine, number: usize, plays: bool) {
    let Some(bout) = engine.ar.fight.known.as_ref().and_then(|known| known.holo.bouts.get(number)) else { return };
    let (at, place) = (bout.from.saturating_sub(BEFORE).max(1), Some(bout.at));
    engine.ar.fight.bout = Some(number);
    engine.ar.fight.wish = Some(Wish { at, place, plays, sought: Default::default(), since: Instant::now() });
    engine.ar.fight.led = None;
}
/// The fight that goes on now: of several the one that is looked at.
pub fn going(known: &Known, now: f32, middle: Option<[f32; 2]>) -> Option<usize> {
    let near = |bout: &Bout| middle.map_or(0.0, |middle| far(bout.at, middle));
    let all = known.holo.bouts.iter().enumerate().filter(|(_, bout)| now + BEFORE as f32 + 8.0 >= bout.from as f32 && now <= (bout.until + AFTER) as f32);
    all.min_by(|a, b| near(a.1).total_cmp(&near(b.1))).map(|(k, _)| k)
}
pub(super) fn letter_side(team: u8) -> &'static str {
    if team == 1 { "Синие" } else { "Красные" }
}
pub(super) fn side(team: u8) -> Color32 {
    COLORS[if team == 1 { 0 } else { 1 }].0
}
const TANK: Color32 = COLORS[6].0;
const HEALER: Color32 = COLORS[4].0;
const CARRY: Color32 = COLORS[2].0;
fn duty(role: &str) -> Option<(Color32, &'static str)> {
    match role {
        "Tank" => Some((TANK, "ТАНК")),
        "Healer" | "Support" => Some((HEALER, if role == "Healer" { "ХИЛ" } else { "ПОДДЕРЖКА" })),
        "RangedAssassin" => Some((CARRY, "КЕРРИ")),
        _ => None,
    }
}
pub fn letter(slot: &str) -> &'static str {
    match slot {
        "Ability1" => "Q",
        "Ability2" => "W",
        "Ability3" => "E",
        "Heroic" => "R",
        "Trait" => "D",
        _ => "1",
    }
}
/// The corners of what encloses them all, one after another.
fn hull(mut all: Vec<(u32, [f32; 2])>) -> Vec<(u32, [f32; 2])> {
    all.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]).then(a.1[1].total_cmp(&b.1[1])));
    let left = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0;
    let half = |all: &mut dyn Iterator<Item = (u32, [f32; 2])>| {
        let mut out: Vec<(u32, [f32; 2])> = Vec::new();
        for one in all {
            while out.len() > 1 && !left(out[out.len() - 2].1, out[out.len() - 1].1, one.1) {
                out.pop();
            }
            out.push(one);
        }
        out.pop();
        out
    };
    let mut around = half(&mut all.iter().copied());
    around.extend(half(&mut all.iter().rev().copied()));
    around
}

pub(super) struct Hero {
    pub player: u8,
    team: u8,
    pub tag: u32,
    at: [f32; 2],
    pub body: f32,
    role: String,
    heals: Option<f32>,
}

/// Adds the layers of this moment to the picture.
pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, view: &View, units: &Units, layer: &mut Layer) {
    follow(engine);
    // beside the buttons of the camera, and under the bar of one's own play
    let bar = if crate::engine_lessons::has_left_the_recording(engine) && !engine.lessons.choice.is_on() { 52.0 } else { 0.0 };
    engine.ar.fight.room = egui::Rect::from_min_max(view.shown.min + egui::vec2(0.0, view.below + 10.0 + bar), view.shown.max - egui::vec2(64.0, 10.0));
    if !engine.ar.fight.open {
        return;
    }
    let Some(now) = engine.position().map(|at| at as f32) else { return };
    engine.ar.fight.hidden = [engine.ar.hidden.heroes, engine.ar.hidden.heroes | engine.ar.hidden.effects];
    let overlay = &engine.ar.fight;
    let known = overlay.known.clone();
    let middle = view.middle();
    let time = ui.input(|input| input.time) as f32;
    let seen = engine.seen();
    let kind_of = |tag: u32| seen.units.iter().find(|unit| unit.tag == tag).and_then(|unit| seen.kinds.get(&unit.kind));
    let heroes: Vec<Hero> = (1..=10u8).filter_map(|player| {
        let tag = engine_ui::hero_of_player(engine, player)?;
        let at = *units.get(&tag)?;
        let person = known.as_ref().and_then(|known| known.holo.people.iter().find(|one| one.place == player));
        let role = person.map(|one| one.role.clone()).or_else(|| overlay.roles.get(kind_of(tag)?).cloned()).unwrap_or_default();
        Some(Hero { player, team: if player <= 5 { 1 } else { 2 }, tag, at, body: person.map_or(0.75, |one| one.body), role, heals: person.and_then(|one| one.heals) })
    }).collect();
    lead(ui, engine, view, &heroes);
    let overlay = &engine.ar.fight;
    let hero = |player: u8| heroes.iter().find(|hero| hero.player == player);
    // what comes in the recording is no answer to what one is asked, and is not so on another way
    let is_recorded = !engine.lessons.choice.is_on() && !crate::engine_lessons::has_left_the_recording(engine);
    let bout = known.as_ref().filter(|_| is_recorded).and_then(|known| going(known, now, middle).map(|k| &known.holo.bouts[k]));
    // who is shown at all: those of the fight, else those in the picture
    let here = |one: &Hero| match bout {
        Some(bout) => bout.players.contains(&one.player) || far(one.at, bout.at) < 20.0,
        None => middle.is_none_or(|middle| far(one.at, middle) < 24.0),
    };
    let near: Vec<&Hero> = heroes.iter().filter(|one| here(one) && !overlay.hides(one.player)).collect();
    let ring = |tag: u32, radius: f32| ring_at(Place::unit(tag, 0.0), radius);
    let below = |tag: u32, step: f32| {
        let off = view.nearer(step);
        Place { at: [off[0], off[1], 0.1], unit: tag }
    };
    let name = |player: u8| known.as_ref().and_then(|known| known.holo.people.iter().find(|one| one.place == player)).map_or_else(String::new, |one| one.hero.clone());

    // what one is asked has the place of the lines
    let is_asked = engine.lessons.choice.is_on();
    if overlay.has(Part::Hull) && !is_asked {
        for team in [1, 2] {
            let own: Vec<(u32, [f32; 2])> = near.iter().filter(|one| one.team == team).map(|one| (one.tag, one.at)).collect();
            let around = hull(own);
            if around.len() > 2 {
                let points = around.iter().map(|one| Place::unit(one.0, 0.0)).collect();
                layer.shapes.push(Shape::new(Form::Area { points }, rgba(side(team))).fill(0.12, Pattern::None).dashes(0.8, 0.5, 0.0).width(0.06).glow(0.5));
            }
        }
    }
    layer.rank = 4;
    if overlay.has(Part::Roles) {
        for one in near.iter().filter(|one| overlay.shows(one.player)) {
            layer.shapes.push(Shape::new(ring(one.tag, one.body + 0.3), rgba(side(one.team))).fill(0.12, Pattern::None).width(0.07));
            if let Some((color, word)) = duty(&one.role) {
                layer.shapes.push(Shape::new(ring(one.tag, one.body + 0.55), rgba(color)).dashes(0.75, 0.35, 0.7).width(0.11).glow(1.1));
                layer.word(below(one.tag, one.body + 1.25), word, color, 11.5, true, 0.95);
            } else if overlay.chosen != 0 {
                layer.shapes.push(Shape::new(ring(one.tag, one.body + 0.55), rgba(Color32::WHITE)).dashes(0.4, 0.3, 0.7).width(0.06));
            }
        }
    }
    layer.rank = 5;
    if overlay.has(Part::Tracers) && !is_asked {
        let mut all: Vec<(&Hero, &Hero)> = Vec::new();
        for a in &near {
            for b in near.iter().filter(|b| b.team == a.team && b.player != a.player) {
                let (first, second) = (duty(&a.role).map(|duty| duty.0), duty(&b.role).map(|duty| duty.0));
                // each pair once: the healer to the others, then the tank to the carry
                if first == Some(HEALER) && matches!(second, Some(TANK | CARRY)) || first == Some(TANK) && second == Some(CARRY) {
                    all.push((a, b));
                }
            }
        }
        for (a, b) in all.into_iter().filter(|(a, b)| overlay.shows(a.player) || overlay.shows(b.player)) {
            let long = far(a.at, b.at);
            if long > 30.0 {
                continue;
            }
            // the reach of a heal goes from body to body
            let reach = a.heals.filter(|_| duty(&a.role).is_some_and(|duty| duty.0 == HEALER)).map(|reach| reach + a.body + b.body);
            let is_out = reach.is_some_and(|reach| long > reach);
            let color = match reach {
                Some(_) if is_out => COLORS[1].0,
                Some(_) => HEALER,
                None => Color32::from_rgb(214, 226, 244),
            };
            let line = Shape::new(Form::Line { from: Place::unit(a.tag, 1.0), to: Place::unit(b.tag, 1.0), arch: 0.0 }, rgba(color)).glow(1.0);
            layer.shapes.push(if is_out { line.dashes(0.45, 0.35, 0.0).width(0.08) } else { line.dashes(1.2, 0.25, 1.6).width(0.07) });
            let text = if is_out { format!("{} · не достаёт", told(long)) } else { told(long) };
            layer.word(Place::over(half_of(a.at, b.at), 1.3), &text, color, 12.5, true, 1.0);
        }
    }
    layer.rank = 8;
    if overlay.has(Part::Ready) && !is_asked {
        let shown: Vec<&Hero> = near.iter().copied().filter(|one| overlay.shows(one.player)).collect();
        super::land::buttons(engine, view, &shown, layer);
    }
    let Some(known) = known.as_ref().filter(|_| is_recorded) else { return };
    let holo = &known.holo;
    if let Some(bout) = bout {
        layer.rank = 3;
        if overlay.has(Part::Focus) {
            for focus in bout.focus.iter().filter(|focus| (focus.from as f32..=focus.until as f32 + 6.0).contains(&now)) {
                let Some(target) = hero(focus.target) else { continue };
                if overlay.hides(focus.target) || !overlay.shows(focus.target) && !focus.by.iter().any(|player| overlay.shows(*player)) {
                    continue;
                }
                let color = side(focus.team);
                for one in focus.by.iter().filter(|player| !overlay.hides(**player)).filter_map(|player| hero(*player)).filter(|one| far(one.at, target.at) < 30.0) {
                    layer.shapes.push(Shape::new(Form::Line { from: Place::unit(one.tag, 1.3), to: Place::unit(target.tag, 1.3), arch: 0.5 }, rgba(color)).dashes(0.5, 0.4, 5.0).width(0.06).glow(1.2));
                }
                let beat = 0.12 * (time * 8.0).sin();
                layer.shapes.push(Shape::new(ring(target.tag, target.body + 0.95 + beat), rgba(color)).dashes(1.0, 0.55, -1.2).width(0.14).glow(1.4));
                layer.word(below(target.tag, target.body + 2.1), &format!("Фокус: {} · {:.0} %", focus.by.len(), 100.0 * focus.share), color, 13.0, true, 1.0);
            }
        }
        layer.rank = 2;
        if overlay.has(Part::Dives) {
            for dive in &bout.dives {
                let shown = fading(since(dive.at, now), 2.0, 2.2);
                if shown <= 0.0 || overlay.hides(dive.by) || overlay.hides(dive.whom) || !overlay.shows(dive.by) && !overlay.shows(dive.whom) || dive.path.len() < 2 {
                    continue;
                }
                let (color, word) = match dive.from {
                    Way::Behind => (Color32::from_rgb(255, 70, 120), "Заход с тыла"),
                    Way::Side => (Color32::from_rgb(255, 146, 60), "Заход с фланга"),
                    Way::Front => (Color32::from_rgb(226, 232, 244), "Заход"),
                };
                let points: Vec<Place> = dive.path.iter().map(|at| Place::ground(*at)).collect();
                layer.shapes.push(Shape::new(Form::Way { points, head: 1.2 }, rgba(color)).dashes(0.8, 0.35, 3.0).width(0.2).glow(1.2).shown(shown));
                if let Some(whom) = hero(dive.whom) {
                    layer.shapes.push(Shape::new(ring(whom.tag, whom.body + 0.8), rgba(color)).fill(0.2, Pattern::Hatch).width(0.08).shown(shown));
                }
                let at = dive.path[dive.path.len() / 2];
                layer.word(Place::over(at, 0.4), &format!("{word}: {}", name(dive.by)), color, 13.0, true, shown);
            }
        }
        layer.rank = 1;
        if overlay.has(Part::Falls) {
            for (k, fall) in bout.falls.iter().enumerate().filter(|(_, fall)| fall.at as f32 <= now && overlay.shows(fall.whom)) {
                let color = side(if fall.whom <= 5 { 1 } else { 2 });
                let age = since(fall.at, now);
                layer.shapes.push(Shape::new(Form::Cross { at: Place::ground(fall.place), radius: 0.95 }, rgba(color)).width(0.2).glow(1.0));
                layer.shapes.push(Shape::new(ring_at(Place::ground(fall.place), 1.35 + 3.0 * (1.0 - age).clamp(0.0, 1.0)), rgba(color)).width(0.08).shown(if age < 1.0 { 1.0 } else { 0.7 }));
                let mut text = format!("{}-я смерть: {}", k + 1, name(fall.whom));
                // why the first one fell is worth reading
                if k == 0 && !fall.why.is_empty() && age < 9.0 {
                    text += &format!("\n{}", fall.why.iter().take(3).cloned().collect::<Vec<_>>().join("\n"));
                }
                let off = view.nearer(1.5);
                layer.word(Place::ground([fall.place[0] + off[0], fall.place[1] + off[1]]), &text, color, if k == 0 { 13.5 } else { 12.0 }, true, 1.0);
            }
        }
    }
    layer.rank = 6;
    if overlay.has(Part::Holds) {
        for hold in holo.holds.iter().filter(|hold| (hold.from as f32..hold.until as f32).contains(&now) && overlay.shows(hold.whom)) {
            let Some(whom) = hero(hold.whom) else { continue };
            let violet = COLORS[5].0;
            layer.shapes.push(Shape::new(Form::Halo { at: Place::unit(whom.tag, 2.4), radius: 0.75 }, rgba(violet)).dashes(0.4, 0.25, 2.5).width(0.12).glow(1.5));
            layer.word(Place::unit(whom.tag, 3.1), &format!("Контроль {} с", told((hold.until as f32 - now) / 16.0)), violet, 11.5, true, 1.0);
        }
    }
    layer.rank = 7;
    if overlay.has(Part::Casts) {
        let first = holo.casts.partition_point(|cast| (cast.at as f32) < now - 2.4 * 16.0);
        for cast in holo.casts[first..].iter().take_while(|cast| cast.at as f32 <= now + 1.0).filter(|cast| overlay.shows(cast.player) && overlay.hidden[1] >> cast.player & 1 == 0) {
            show_cast(cast, since(cast.at, now), middle, &hero, overlay, layer);
        }
    }
    layer.rank = 2;
    if overlay.has(Part::Mistakes) {
        for moment in known.report.moments.iter().filter(|moment| moment.id == "mistake") {
            let age = since(moment.at, now);
            let shown = fading(age, 1.5, (since(moment.at, moment.until as f32) + 4.0).clamp(4.0, 10.0));
            if shown <= 0.0 || !moment.players.is_empty() && !moment.players.iter().any(|player| overlay.shows(*player)) {
                continue;
            }
            let orange = Color32::from_rgb(255, 158, 44);
            let own: Vec<&Hero> = moment.players.iter().filter(|player| !overlay.hides(**player)).filter_map(|player| hero(*player)).collect();
            for one in &own {
                layer.shapes.push(Shape::new(ring(one.tag, one.body + 1.15), rgba(orange)).fill(0.22, Pattern::Moving).width(0.1).shown(shown));
            }
            let place = match (own.first(), moment.place) {
                (Some(one), _) => below(one.tag, one.body + 2.9),
                (None, Some(at)) => {
                    layer.shapes.push(Shape::new(ring_at(Place::ground(at), 2.2), rgba(orange)).fill(0.22, Pattern::Moving).width(0.1).shown(shown));
                    Place::over(at, 0.3)
                }
                _ => continue,
            };
            layer.word(place, &moment.title, orange, 13.0, true, shown);
        }
    }
    if overlay.has(Part::Trails) {
        let end = ((now - holo.first as f32) / holo.every.max(1) as f32).max(0.0) as usize;
        for (k, way) in holo.ways.iter().enumerate() {
            let player = k as u8 + 1;
            if !(overlay.chosen != 0 && overlay.shows(player) || overlay.chosen == 0 && near.iter().any(|one| one.player == player)) || end >= way.len() {
                continue;
            }
            let last: Vec<Place> = way[end.saturating_sub(16)..=end].iter().rev().take_while(|at| at[0] >= 0).map(|at| Place::ground([f32::from(at[0]) / 10.0, f32::from(at[1]) / 10.0])).collect();
            // from the newest back; the older half fainter
            for (part, shown) in [(&last[..last.len().min(9)], 0.85), (last.get(8..).unwrap_or(&[]), 0.4)] {
                if part.len() > 1 {
                    layer.shapes.push(Shape::new(Form::Way { points: part.to_vec(), head: 0.0 }, rgba(side(if player <= 5 { 1 } else { 2 }))).dashes(0.35, 0.3, 0.0).width(0.13).shown(shown));
                }
            }
        }
    }
    if overlay.has(Part::Towers) {
        for tower in holo.towers.iter().filter(|tower| tower.reach > 0.0 && (tower.came as f32..tower.gone as f32).contains(&now) && middle.is_none_or(|middle| far(tower.at, middle) < 34.0)) {
            layer.shapes.push(Shape::new(ring_at(Place::ground(tower.at), tower.body + tower.reach), rgba(side(tower.team))).fill(0.1, Pattern::Dots).dashes(0.9, 0.4, 0.0).width(0.09));
        }
    }
    for (part, light) in [(Part::Weapons, 0.0), (Part::Sight, 0.05)] {
        if overlay.has(part) {
            for one in near.iter().filter(|one| overlay.shows(one.player)) {
                let Some(person) = holo.people.iter().find(|person| person.place == one.player) else { continue };
                let radius = if part == Part::Weapons { person.body + person.weapon } else { person.sight };
                if radius > 0.0 {
                    let shape = Shape::new(ring(one.tag, radius), rgba(side(one.team)));
                    layer.shapes.push(if light > 0.0 { shape.fill(light, Pattern::None).dashes(0.4, 0.5, 0.0).width(0.05).glow(0.3) } else { shape.width(0.05).glow(0.6) });
                }
            }
        }
    }
    layer.rank = 6;
    if let Some(land) = &holo.land {
        if overlay.has(Part::Waves) {
            super::land::waves(known, land, view, now, middle, layer);
        }
        if overlay.has(Part::Camps) {
            super::land::camps(land, view, now, middle, layer);
        }
        layer.rank = 9;
        if overlay.has(Part::Lost) {
            super::land::experience(land, view, now, middle, &|player| hero(player).map(|one| one.at), layer);
        }
    } else if overlay.has(Part::Lost) {
        layer.rank = 9;
        let first = holo.lost.partition_point(|one| (one.at as f32) < now - 5.0 * 16.0);
        for one in holo.lost[first..].iter().take_while(|one| one.at as f32 <= now) {
            let shown = fading(since(one.at, now), 0.0, 5.0);
            let color = side(one.team);
            layer.shapes.push(Shape::new(ring_at(Place::ground(one.place), 0.5), rgba(color)).fill(0.35, Pattern::Dots).width(0.06).shown(shown));
            layer.word(Place::over(one.place, 0.8), &format!("−{:.0} опыта", one.xp), color, 11.0, false, shown);
        }
    }
}
/// The camera stays with those who fight, in the part of the picture the panel leaves free.
fn lead(ui: &egui::Ui, engine: &mut Engine, view: &View, heroes: &[Hero]) {
    let Some((number, at)) = engine.ar.fight.led else { return };
    let Some(bout) = engine.ar.fight.known.as_ref().and_then(|known| known.holo.bouts.get(number).cloned()) else { return };
    let now = engine.position().unwrap_or(0.0) as f32;
    let is_moved = engine.look_at.is_some() || engine.focus.is_some() || ui.input(|input| input.pointer.middle_down());
    if is_moved || engine.seeking.is_some() || now > (bout.until + AFTER) as f32 || now + ((BEFORE * 3) as f32) < bout.from as f32 {
        engine.ar.fight.led = None;
        return;
    }
    let own: Vec<[f32; 2]> = heroes.iter().filter(|one| bout.players.contains(&one.player) && far(one.at, at) < 22.0).map(|one| one.at).collect();
    let n = own.len().max(1) as f32;
    let to = if own.is_empty() { at } else { [own.iter().map(|at| at[0]).sum::<f32>() / n, own.iter().map(|at| at[1]).sum::<f32>() / n] };
    let part = 1.0 - (-ui.input(|input| input.stable_dt).min(0.1) * 1.3).exp();
    let at = [at[0] + (to[0] - at[0]) * part, at[1] + (to[1] - at[1]) * part];
    engine.ar.fight.led = Some((number, at));
    let aside = if engine.ar.fight.wishes.small { 0.0 } else { 190.0 };
    let off = view.middle().zip(view.ground_at(view.shown.center() + egui::vec2(aside, 0.0))).map_or([0.0; 2], |(from, to)| [to[0] - from[0], to[1] - from[1]]);
    engine.look_at = Some([at[0] + off[0], at[1] + off[1]]);
}
fn show_cast<'a>(cast: &Cast, age: f32, middle: Option<[f32; 2]>, hero: &impl Fn(u8) -> Option<&'a Hero>, overlay: &Overlay, layer: &mut Layer) {
    if middle.is_some_and(|middle| far(cast.from, middle) > 34.0) {
        return;
    }
    let is_great = cast.slot == "Heroic";
    let shown = fading(age.max(0.0), 0.3, if is_great { 2.4 } else { 1.7 });
    if shown <= 0.0 {
        return;
    }
    let color = side(if cast.player <= 5 { 1 } else { 2 });
    let bright = if is_great { COLORS[2].0 } else { color };
    let width = if is_great { 0.16 } else { 0.09 };
    let to = cast.whom.and_then(hero).filter(|one| one.player != cast.player).map(|one| (Place::unit(one.tag, 0.0), one.at)).or(cast.to.filter(|to| far(*to, cast.from) > 0.8).map(|to| (Place::ground(to), to)));
    if let Some((place, _)) = to {
        layer.shapes.push(Shape::new(Form::Way { points: vec![Place::ground(cast.from), place], head: 0.7 }, rgba(bright)).dashes(0.7, 0.3, 4.0).width(width).shown(shown));
        let radius = if cast.area > 0.0 { cast.area } else { 0.6 };
        // where it lands: it opens in a third of a second
        layer.shapes.push(Shape::new(ring_at(place, radius * (age / 0.3).clamp(0.2, 1.0)), rgba(bright)).fill(if cast.area > 0.0 { 0.22 } else { 0.4 }, Pattern::Dots).width(width).shown(shown));
    } else {
        let at = hero(cast.player).map_or(Place::ground(cast.from), |one| Place::unit(one.tag, 0.0));
        let radius = if cast.area > 0.0 { cast.area } else { 1.6 };
        layer.shapes.push(Shape::new(ring_at(at, radius * (age / 0.35).clamp(0.2, 1.0)), rgba(bright)).fill(0.1, Pattern::None).width(width).shown(shown));
    }
    let unit = overlay.known.as_ref().and_then(|known| known.holo.people.iter().find(|one| one.place == cast.player)).map(|one| one.unit.clone()).unwrap_or_default();
    let name = overlay.names.get(&(unit, cast.ability.clone())).cloned().unwrap_or_default();
    let mut text = format!("{} {name}", letter(&cast.slot));
    match cast.hits.len() {
        0 if cast.shot => text += " · мимо",
        n if n > 1 => text += &format!(" · попал в {n}"),
        _ => {}
    }
    layer.rank = if is_great { 3 } else { 7 };
    let place = to.map_or(Place::over(cast.from, 0.4), |(_, at)| Place::over(half_of(cast.from, at), 0.4));
    layer.word(place, text.trim(), bright, if is_great { 15.0 } else { 12.0 }, true, shown);
}

/// engine ar open|close | <layer> on|off | only <player> ... | all | fight <n> [play] | next | small on|off | every on|off | look <layers>
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    let overlay = &mut engine.ar.fight;
    let switch = |word: &str| match word {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("on or off".to_owned()),
    };
    match words {
        ["open"] => overlay.open = true,
        ["close"] => overlay.open = false,
        ["small", on] => overlay.wishes.small = switch(on)?,
        ["every", on] => overlay.wishes.all = switch(on)?,
        ["all"] => overlay.chosen = 0,
        ["only", players @ ..] => overlay.chosen = players.iter().filter_map(|player| player.parse::<u16>().ok()).filter(|player| (1..=10).contains(player)).fold(0, |all, player| all | 1 << player),
        ["view", name] => overlay.wishes.on = super::panel::view(name).ok_or("no such view")?,
        ["none"] => overlay.wishes.on = [false; PARTS.len()],
        ["fight", number, rest @ ..] => {
            let number: usize = number.parse().map_err(|_| "a fight's number")?;
            let number = *overlay.listed().get(number.wrapping_sub(1)).ok_or("no such fight")?;
            go_to(engine, number, rest == ["play"]);
        }
        [part, on] => {
            let part = PARTS.into_iter().find(|one| format!("{one:?}").eq_ignore_ascii_case(part)).ok_or(format!("no layer {part}"))?;
            overlay.wishes.on[part as usize] = switch(on)?;
        }
        _ => return Err("ar what?".to_owned()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_hull_goes_around() {
        let all = vec![(1, [0.0, 0.0]), (2, [4.0, 0.0]), (3, [2.0, 1.0]), (4, [4.0, 4.0]), (5, [0.0, 4.0])];
        let around: Vec<u32> = hull(all).iter().map(|one| one.0).collect();
        assert_eq!(around.len(), 4);
        assert!(!around.contains(&3));
        assert!(hull(vec![(1, [0.0, 0.0]), (2, [1.0, 1.0])]).len() <= 2);
    }
    #[test]
    fn it_comes_and_goes() {
        assert_eq!(fading(-2.1, 2.0, 2.0), 0.0);
        assert_eq!(fading(0.0, 2.0, 2.0), 1.0);
        assert!(fading(1.8, 2.0, 2.0) < 0.5);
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
