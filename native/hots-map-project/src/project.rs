//! What stands on the map, and every way to change it.
use crate::{
    area::{Area, Remade},
    camp::Camp,
    role::Role,
    duty::Duty,
    history::{Change, History, Step},
    paint::{Paint, Pencil, Sets, Shape, Swap, Trace},
    kinds::Kinds,
    lines::{Bend, Cast, Caster, Line},
    own::Own,
    pick::Clip,
    place::{Angle, At, Fixed, Grid, Symmetry, ONE},
    ramps::Ramp,
    relief::{Below, Brush, Relief, Stroke},
    rules::Rule,
    scene::{Backdrop, Music, Picture, Sound, Waves},
    story::Shot,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Never given twice in a map: a rule about camp 7 means it after every edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Id(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hero {
    /// In the game's data.
    pub name: String,
    pub level: u8,
    /// "TIER:BUTTON", both from 1.
    pub talents: Vec<String>,
    pub skin: String,
    pub mount: String,
    /// The behavior that counts, and its count.
    pub quests: Vec<(String, i32)>,
}
/// What is only seen and never in the way: a tree, a fence, a lamp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decor {
    /// The decoration (CActorDoodad) in the game's data.
    pub name: String,
    /// Which of its models.
    pub variation: u16,
    pub scale: Fixed,
    /// Over the ground: it stands on something else.
    #[serde(skip_serializing_if = "Fixed::is_nothing")]
    pub height: Fixed,
    /// Whether one walks around it, when that is said against what its model is like.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solid: Option<bool>,
}
impl Default for Decor {
    fn default() -> Self {
        Self { name: String::new(), variation: 0, scale: Fixed(ONE), height: Fixed(0), solid: None }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A building, a troop, a creature: its name in the game's data.
    Unit(String),
    Hero(Hero),
    Decor(Decor),
    /// It comes when the map is played: while it is edited the engine has nothing of it.
    Camp(Camp),
}
impl What {
    pub fn name(&self) -> &str {
        match self {
            Self::Unit(name) => name,
            Self::Hero(hero) => &hero.name,
            Self::Decor(decor) => &decor.name,
            Self::Camp(camp) => camp.kind.name(),
        }
    }
}
/// The one on the other side: what is done to one is done to both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pair {
    pub with: Id,
    pub by: Symmetry,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    #[serde(flatten)]
    pub what: What,
    /// 1 to 5 and 6 to 10 the heroes' players, 11 and 12 the sides' buildings and troops, 0 nobody's.
    pub player: u8,
    pub at: At,
    #[serde(default)]
    pub facing: Angle,
    /// Shares of the most there can be; none: whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life: Option<Fixed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<Fixed>,
    /// What it does when the map is played, and when it comes; none: it stands there from the beginning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duty: Option<Duty>,
    /// What it is in the map's mechanics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair: Option<Pair>,
}
impl Thing {
    /// Which way it stands on the ground: a belt lies the way it carries, however it was turned.
    pub fn faces(&self) -> Angle {
        crate::role::belt(self.what.name()).map_or(self.facing, Angle::of)
    }
    pub fn unit(name: &str, player: u8, at: At, facing: Angle) -> Self {
        let facing = crate::role::belt(name).map_or(facing, Angle::of);
        Self { what: What::Unit(name.to_owned()), player, at, facing, life: None, energy: None, duty: None, role: Role::of(name), pair: None }
    }
    pub fn hero(hero: Hero, player: u8, at: At, facing: Angle) -> Self {
        Self { what: What::Hero(hero), player, at, facing, life: None, energy: None, duty: None, role: None, pair: None }
    }
    /// Nobody's: a decoration has no side.
    pub fn decor(decor: Decor, at: At, facing: Angle) -> Self {
        Self { what: What::Decor(decor), player: 0, at, facing, life: None, energy: None, duty: None, role: None, pair: None }
    }
    /// Nobody's until a side has taken it.
    pub fn camp(camp: Camp, at: At, facing: Angle) -> Self {
        Self { what: What::Camp(camp), player: 0, at, facing, life: None, energy: None, duty: None, role: None, pair: None }
    }
    pub fn is_decor(&self) -> bool {
        matches!(self.what, What::Decor(_))
    }
    pub fn is_camp(&self) -> bool {
        matches!(self.what, What::Camp(_))
    }
    /// What the engine has a unit for: only that has an owner and life.
    pub fn is_unit(&self) -> bool {
        matches!(self.what, What::Unit(_) | What::Hero(_))
    }
    fn seated(mut self, kinds: &Kinds) -> Self {
        self.at = kinds.seat(self.what.name(), self.at);
        self
    }
    pub(crate) fn turned(mut self, kinds: &Kinds, by: Angle, around: At) -> Self {
        self.at = self.at.around(around, by);
        if let Some(duty) = &mut self.duty {
            duty.way.iter_mut().for_each(|at| *at = at.around(At::default(), by));
        }
        (self.what, self.facing) = match self.what {
            What::Unit(name) => {
                let (name, facing) = kinds.turned(&name, self.facing, by);
                (What::Unit(name), facing)
            }
            other => (other, self.facing.turned(by)),
        };
        self
    }
    /// As it is seen in the mirror; the owner stays.
    pub(crate) fn mirrored(mut self, kinds: &Kinds, by: Symmetry, middle: At) -> Self {
        self.at = by.place(self.at, middle);
        if let Some(duty) = &mut self.duty {
            duty.way.iter_mut().for_each(|at| *at = by.place(*at, At::default()));
        }
        (self.what, self.facing) = match self.what {
            What::Unit(name) => {
                let (name, facing) = kinds.mirrored(&name, self.facing, by);
                (What::Unit(name), facing)
            }
            What::Camp(mut camp) => {
                if by.mirrors_about().is_some() {
                    camp.mirror();
                }
                (What::Camp(camp), by.angle(self.facing))
            }
            other => (other, by.angle(self.facing)),
        };
        self
    }
    fn for_the_other_side(mut self) -> Self {
        self.player = other_side(self.player);
        if let Some(Role::Altar { who, .. }) = &mut self.role {
            *who = who.other();
        }
        self
    }
}
/// Whose is on the other side what is this player's here.
pub fn other_side(player: u8) -> u8 {
    match player {
        1..=5 => player + 5,
        6..=10 => player - 5,
        11 => 12,
        12 => 11,
        _ => player,
    }
}

/// The numbers of what grows begin here: no thing of a map gets that far.
const GROWN: u32 = 0x8000_0000;

/// By day the map has its own light, by night this one (CLight).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub night: String,
    /// Seconds of the day, of the night, and until the one has become the other.
    pub day: Fixed,
    pub long: Fixed,
    pub dusk: Fixed,
}
impl Default for Day {
    fn default() -> Self {
        Self { night: "StormGardenofTerrorNight".to_owned(), day: Fixed::of(120.0), long: Fixed::of(60.0), dusk: Fixed::of(8.0) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    /// The map below, by its name in the client's list.
    pub ground: String,
    /// What the sides are the same about.
    pub middle: At,
    pub symmetry: Symmetry,
    pub grid: Grid,
    /// The light (CLight) in the game's data; empty: the ground's own.
    pub light: String,
    /// While it is played a side sees only what its own see.
    pub fog: bool,
    /// Day and night by turns.
    pub day: Option<Day>,
    /// The film before it is played.
    pub intro: Vec<Shot>,
    /// What happens when, while it is played.
    pub rules: Vec<Rule>,
    /// What is heard on it (scene.rs); empty names: the ground's own.
    pub music: Music,
    pub sounds: Vec<Sound>,
    /// Two corners of the square the camera stays in.
    pub bounds: Option<[At; 2]>,
    /// The troops of the lanes; none: the game's own.
    pub waves: Option<Waves>,
    /// Words of its own for the game's script (Galaxy).
    pub script: String,
    /// The picture to draw after.
    pub backdrop: Option<Backdrop>,
    /// The pictures of the ground's textures are so many times as large as those of its map; none: as large.
    pub pattern: Option<Fixed>,
    /// The user's own pictures among the textures (`Paint::textures`), by the names they have there.
    pub pictures: BTreeMap<String, Picture>,
    /// What was made of the ground.
    pub(crate) relief: Relief,
    /// What was painted over it.
    pub(crate) paint: Paint,
    /// Roads and rivers, over both.
    pub(crate) lines: BTreeMap<Id, Line>,
    /// Forests, mountains, villages, between the hand's work and the lines.
    pub(crate) areas: BTreeMap<Id, Area>,
    /// What grows in them, as it was made last: no part of the files and of no step.
    pub(crate) grown: BTreeMap<Id, (Id, Thing)>,
    pub(crate) next_grown: u32,
    /// The ground is one made for this map: none of the game's, none of the client's own.
    pub own: Option<Own>,
    pub(crate) things: BTreeMap<Id, Thing>,
    pub(crate) next: u32,
    pub(crate) history: History,
}

/// One edit while it goes on: it knows what was.
struct Work<'a> {
    things: &'a mut BTreeMap<Id, Thing>,
    next: &'a mut u32,
    was: BTreeMap<Id, Option<Thing>>,
}
impl Work<'_> {
    fn set(&mut self, id: Id, thing: Option<Thing>) {
        let was = match thing {
            Some(thing) => self.things.insert(id, thing),
            None => self.things.remove(&id),
        };
        self.was.entry(id).or_insert(was);
    }
    fn change(&mut self, id: Id, how: impl FnOnce(&mut Thing)) {
        if let Some(mut thing) = self.things.get(&id).cloned() {
            how(&mut thing);
            self.set(id, Some(thing));
        }
    }
    fn add(&mut self, thing: Thing) -> Id {
        let id = Id(*self.next);
        *self.next += 1;
        self.set(id, Some(thing));
        id
    }
    /// The one that is left is a pair no more.
    fn remove(&mut self, id: Id) {
        let pair = self.things.get(&id).and_then(|t| t.pair);
        self.set(id, None);
        if let Some(pair) = pair {
            self.change(pair.with, |t| t.pair = None);
        }
    }
}

impl Project {
    pub fn new(name: &str, ground: &str, middle: At) -> Self {
        Self {
            name: name.to_owned(),
            ground: ground.to_owned(),
            middle,
            symmetry: Symmetry::None,
            grid: Grid::default(),
            light: String::new(),
            fog: false,
            day: None,
            intro: Vec::new(),
            rules: Vec::new(),
            music: Music::default(),
            sounds: Vec::new(),
            bounds: None,
            waves: None,
            script: String::new(),
            backdrop: None,
            pattern: None,
            pictures: BTreeMap::new(),
            relief: Relief::default(),
            paint: Paint::default(),
            lines: BTreeMap::new(),
            areas: BTreeMap::new(),
            grown: BTreeMap::new(),
            next_grown: GROWN,
            own: None,
            things: BTreeMap::new(),
            next: 1,
            history: History::default(),
        }
    }
    pub fn things(&self) -> impl Iterator<Item = (Id, &Thing)> {
        self.things.iter().map(|(id, thing)| (*id, thing))
    }
    /// ... and with them what grows in the areas.
    pub fn all_things(&self) -> impl Iterator<Item = (Id, &Thing)> {
        self.things().chain(self.grown.iter().map(|(id, (_, thing))| (*id, thing)))
    }
    pub fn get(&self, id: Id) -> Option<&Thing> {
        self.things.get(&id).or_else(|| self.grown.get(&id).map(|grown| &grown.1))
    }
    /// The area a thing grows in; none: it was put by hand.
    pub fn grows_in(&self, id: Id) -> Option<Id> {
        self.grown.get(&id).map(|grown| grown.0)
    }
    pub fn len(&self) -> usize {
        self.things.len()
    }
    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }
    pub fn history(&self) -> &History {
        &self.history
    }

    /// `edit` tells whom it has touched, the ones that lead first: their pairs follow them.
    fn step(&mut self, kinds: &Kinds, name: &str, edit: impl FnOnce(&mut Work) -> Vec<Id>) -> Vec<Change> {
        let middle = self.middle;
        let mut work = Work { things: &mut self.things, next: &mut self.next, was: BTreeMap::new() };
        let led = edit(&mut work);
        let mut settled = HashSet::new();
        for id in &led {
            if !settled.insert(*id) {
                continue;
            }
            let Some(thing) = work.things.get(id).cloned() else { continue };
            let seated = thing.clone().seated(kinds);
            if seated != thing {
                work.set(*id, Some(seated.clone()));
            }
            let thing = seated;
            let Some(pair) = thing.pair else { continue };
            settled.insert(pair.with);
            let other = Thing { pair: Some(Pair { with: *id, by: pair.by }), ..thing.mirrored(kinds, pair.by, middle).for_the_other_side() };
            if work.things.get(&pair.with) != Some(&other) {
                work.set(pair.with, Some(other));
            }
        }
        // a player has one hero: the one that came last, and of those that came together the first
        let mut has: BTreeMap<u8, Id> = BTreeMap::new();
        let touched: Vec<Id> = led.iter().copied().chain(work.was.keys().copied()).collect();
        for id in touched {
            if let Some(Thing { what: What::Hero(_), player, .. }) = work.things.get(&id) {
                has.entry(*player).or_insert(id);
            }
        }
        let too_many: Vec<Id> = work.things.iter().filter(|(id, t)| matches!(t.what, What::Hero(_)) && has.get(&t.player).is_some_and(|one| one != *id)).map(|(id, _)| *id).collect();
        for id in too_many {
            work.remove(id);
        }
        let was = work.was;
        let changes: Vec<Change> = was.into_iter().map(|(id, was)| Change { id, was, is: self.things.get(&id).cloned() }).filter(|c| c.was != c.is).collect();
        if !changes.is_empty() {
            self.history.push(Step { changes: changes.clone(), ..Step::named(name) });
        }
        changes
    }
    /// What would come to stand on the other side with it; none on the line itself, and on a map whose sides are not the same.
    pub fn other(&self, kinds: &Kinds, thing: &Thing) -> Option<Thing> {
        let there = Thing { at: kinds.seat(thing.what.name(), thing.at), ..thing.clone() };
        let is_paired = self.symmetry != Symmetry::None && self.symmetry.place(there.at, self.middle) != there.at;
        is_paired.then(|| there.mirrored(kinds, self.symmetry, self.middle).for_the_other_side())
    }
    fn paired(work: &mut Work, kinds: &Kinds, id: Id, by: Symmetry, middle: At) {
        let Some(thing) = work.things.get(&id).filter(|t| t.pair.is_none()).cloned() else { return };
        // what stands on the line itself has no other side
        if by == Symmetry::None || by.place(thing.at, middle) == thing.at {
            return;
        }
        let other = Thing { pair: Some(Pair { with: id, by }), ..thing.mirrored(kinds, by, middle).for_the_other_side() };
        let with = work.add(other);
        work.change(id, |t| t.pair = Some(Pair { with, by }));
    }

    /// Each gets its pair when the map is the same on both sides. The second value: those that were put, without the pairs.
    pub fn put(&mut self, kinds: &Kinds, things: Vec<Thing>) -> (Vec<Change>, Vec<Id>) {
        let (by, middle, mut ids) = (self.symmetry, self.middle, Vec::new());
        let name = match &things[..] {
            [one] => format!("Поставить: {}", one.what.name()),
            all => format!("Поставить: {}", all.len()),
        };
        let changes = self.step(kinds, &name, |work| {
            for thing in things {
                let id = work.add(Thing { pair: None, ..thing });
                Self::paired(work, kinds, id, by, middle);
                ids.push(id);
            }
            ids.clone()
        });
        ids.retain(|id| self.things.contains_key(id));
        (changes, ids)
    }
    pub fn paste(&mut self, kinds: &Kinds, clip: &Clip, at: At) -> (Vec<Change>, Vec<Id>) {
        self.put(kinds, clip.at(at))
    }
    pub fn remove(&mut self, kinds: &Kinds, ids: &[Id]) -> Vec<Change> {
        self.step(kinds, &named("Убрать", ids), |work| {
            for id in ids {
                let pair = work.things.get(id).and_then(|t| t.pair);
                work.remove(*id);
                if let Some(pair) = pair {
                    work.remove(pair.with);
                }
            }
            Vec::new()
        })
    }
    pub fn shift(&mut self, kinds: &Kinds, ids: &[Id], by: At) -> Vec<Change> {
        self.change(kinds, "Передвинуть", ids, |t| t.at = t.at.plus(by))
    }
    pub fn turn(&mut self, kinds: &Kinds, ids: &[Id], by: Angle, around: At) -> Vec<Change> {
        self.change(kinds, "Повернуть", ids, |t| *t = t.clone().turned(kinds, by, around))
    }
    /// Anything else of them: the owner, life, a hero's level.
    pub fn change(&mut self, kinds: &Kinds, name: &str, ids: &[Id], how: impl Fn(&mut Thing)) -> Vec<Change> {
        self.step(kinds, &named(name, ids), |work| {
            for id in ids {
                work.change(*id, |t| {
                    let pair = t.pair;
                    how(t);
                    t.pair = pair;
                });
            }
            ids.to_vec()
        })
    }
    /// From here on each of them goes its own way.
    pub fn part(&mut self, kinds: &Kinds, ids: &[Id]) -> Vec<Change> {
        self.step(kinds, &named("Разорвать пару", ids), |work| {
            for id in ids {
                if let Some(pair) = work.things.get(id).and_then(|t| t.pair) {
                    work.change(*id, |t| t.pair = None);
                    work.change(pair.with, |t| t.pair = None);
                }
            }
            Vec::new()
        })
    }
    /// Those that have no pair get one on the other side.
    pub fn join(&mut self, kinds: &Kinds, ids: &[Id]) -> Vec<Change> {
        let (by, middle) = (self.symmetry, self.middle);
        self.step(kinds, &named("Повторить на другой стороне", ids), |work| {
            for id in ids {
                Self::paired(work, kinds, *id, by, middle);
            }
            ids.to_vec()
        })
    }

    pub fn relief(&self) -> &Relief {
        &self.relief
    }
    /// The brush once, in a stroke that goes on.
    pub fn dab(&mut self, stroke: &mut Stroke, brush: Brush, at: At, below: Below) {
        self.relief.dab(stroke, brush, at, self.symmetry, self.middle, below);
    }
    /// All of the stroke is one step. False: nothing has changed.
    pub fn stroked(&mut self, stroke: Stroke, name: &str) -> bool {
        let land = self.relief.patches(&stroke.before);
        let has = !land.is_empty();
        if has {
            self.history.push(Step { land, ..Step::named(name) });
        }
        has
    }
    /// The stroke has not been.
    pub fn unstroked(&mut self, stroke: Stroke) {
        self.relief = stroke.before;
    }
    pub fn slope(&mut self, brush: Brush, from: At, to: At, below: Below, name: &str) -> bool {
        let stroke = Stroke::new(&self.relief);
        self.relief.slope(brush, from, to, self.symmetry, self.middle, below);
        self.stroked(stroke, name)
    }

    /// A ridge or a gorge, one step. False: nothing came of it.
    pub fn ridge(&mut self, brush: Brush, by: i32, from: At, to: At, seed: u32, below: Below, name: &str) -> bool {
        let stroke = Stroke::new(&self.relief);
        self.relief.ridge(brush, by, from, to, seed, self.symmetry, self.middle, below);
        self.stroked(stroke, name)
    }

    /// Slopes as `Relief::fit` found them, one step. False: there was none.
    pub fn add_ramps(&mut self, all: &[Ramp], name: &str) -> bool {
        let stroke = Stroke::new(&self.relief);
        all.iter().for_each(|ramp| self.relief.add_ramp(*ramp));
        self.stroked(stroke, name)
    }
    /// The hand's own slope at a place goes away, with the one on the other side.
    pub fn drop_ramps(&mut self, place: [f64; 2], name: &str) -> bool {
        let stroke = Stroke::new(&self.relief);
        let gone: Vec<Ramp> = self.relief.ramps().filter(|ramp| ramp.is_at(place, 0.0)).flat_map(|ramp| std::iter::once(*ramp).chain(ramp.mirrored(self.symmetry, self.middle))).collect();
        self.relief.drop_ramps(&|ramp| gone.contains(ramp));
        self.stroked(stroke, name)
    }

    pub(crate) fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }
    pub(crate) fn relief_mut(&mut self) -> &mut Relief {
        &mut self.relief
    }
    pub(crate) fn paint_mut(&mut self) -> &mut Paint {
        &mut self.paint
    }
    pub fn paint(&self) -> &Paint {
        &self.paint
    }
    /// The pencil once, in a stroke that goes on.
    pub fn draw(&mut self, trace: &mut Trace, pencil: Pencil, shape: Shape, sets: Sets) {
        self.paint.draw(trace, pencil, shape, self.symmetry, self.middle, sets);
    }
    /// Replace a terrain block from a procedural brush. Samples are taken
    /// at texel centres in world coordinates, including along block borders.
    /// The caller groups blocks into one undo step via a Trace and drawn().
    pub fn paint_block(&mut self, block: [i32; 2], sample: impl Fn([f64; 2]) -> [f32; 8]) {
        use crate::paint::{BLOCK, Coat, POINTS, SIDE, whole};
        let mut points = Vec::with_capacity((SIDE * SIDE) as usize);
        let at = |i: usize, k: i32| {
            f64::from(block[i]) * f64::from(BLOCK) + (f64::from(k) + 0.5) / f64::from(POINTS)
        };
        for y in 0..SIDE {
            for x in 0..SIDE {
                let weights = sample([at(0, x), at(1, y)]);
                let mut shares = [0.0; 9];
                for (to, w) in shares.iter_mut().zip(weights) {
                    if w.is_finite() { *to = w.clamp(0.0, 1.0); }
                }
                shares[8] = (1.0 - shares[..8].iter().sum::<f32>()).max(0.0);
                points.push(whole(shares));
            }
        }
        let coat = Coat::of(points);
        self.paint.put(block, coat.as_ref());
    }
    /// All of the stroke is one step. False: nothing has changed.
    pub fn drawn(&mut self, trace: Trace, name: &str) -> bool {
        let paint = self.paint.dyes(trace.was());
        let has = !paint.is_empty();
        if has {
            self.history.push(Step { paint, ..Step::named(name) });
        }
        has
    }
    /// The stroke has not been.
    pub fn undrawn(&mut self, trace: Trace) {
        self.paint = trace.before();
    }
    /// Another texture in a place of the map's list, None: the ground's own again. All that is painted with this place changes with it.
    pub fn swap(&mut self, place: u8, texture: Option<&str>, name: &str) -> bool {
        let is = texture.map(str::to_owned);
        let was = self.paint.swap(place, is.as_ref());
        let has = was != is;
        if has {
            self.history.push(Step { swaps: vec![Swap { place, was, is }], ..Step::named(name) });
        }
        has
    }

    pub fn lines(&self) -> impl Iterator<Item = (Id, &Line)> {
        self.lines.iter().map(|(id, line)| (*id, line))
    }
    pub fn line(&self, id: Id) -> Option<&Line> {
        self.lines.get(&id)
    }
    /// A line gets a number of its own, as a thing does; it is no step yet.
    pub fn new_line(&mut self, line: Line) -> Id {
        let id = Id(self.next);
        self.next += 1;
        self.lines.insert(id, line);
        id
    }
    /// The line while it is being drawn or dragged: no step yet.
    pub fn bend(&mut self, id: Id, line: Option<Line>) {
        match line {
            Some(line) => drop(self.lines.insert(id, line)),
            None => drop(self.lines.remove(&id)),
        }
    }
    /// What was done to the line since it was so is one step. False: nothing has changed.
    pub fn bent(&mut self, id: Id, was: Option<Line>, name: &str) -> bool {
        let is = self.lines.get(&id).cloned();
        let has = was != is;
        if has {
            self.history.push(Step { lines: vec![Bend { id, was, is }], ..Step::named(name) });
        }
        has
    }
    /// The line becomes work of the hand's own: `cast` is the hand's work with this line alone over it. False: there is no such line.
    pub fn bake(&mut self, id: Id, cast: &Cast, name: &str) -> bool {
        let Some(line) = self.lines.remove(&id) else { return false };
        let (relief, paint) = (std::mem::replace(&mut self.relief, cast.relief.clone()), std::mem::replace(&mut self.paint, cast.paint.clone()));
        let (land, dyes) = (self.relief.patches(&relief), self.paint.dyes(&paint));
        self.history.push(Step { land, paint: dyes, lines: vec![Bend { id, was: Some(line), is: None }], ..Step::named(name) });
        true
    }
    pub fn areas(&self) -> impl Iterator<Item = (Id, &Area)> {
        self.areas.iter().map(|(id, area)| (*id, area))
    }
    pub fn area(&self, id: Id) -> Option<&Area> {
        self.areas.get(&id)
    }
    /// An area gets a number of its own, as a thing does; it is no step yet.
    pub fn new_area(&mut self, area: Area) -> Id {
        let id = Id(self.next);
        self.next += 1;
        self.areas.insert(id, area);
        id
    }
    /// The area while it is being drawn or dragged: no step yet.
    pub fn remake(&mut self, id: Id, area: Option<Area>) {
        match area {
            Some(area) => drop(self.areas.insert(id, area)),
            None => drop(self.areas.remove(&id)),
        }
    }
    /// What was done to the area since it was so is one step. False: nothing has changed.
    pub fn remade(&mut self, id: Id, was: Option<Area>, name: &str) -> bool {
        let is = self.areas.get(&id).cloned();
        let has = was != is;
        if has {
            self.history.push(Step { areas: vec![Remade { id, was, is }], ..Step::named(name) });
        }
        has
    }
    /// The sides of a map of one's own were moved since they were so: one step.
    pub fn sided(&mut self, was: Own, name: &str) -> bool {
        let is = self.own.clone().filter(|is| *is != was);
        if let Some(is) = &is {
            self.history.push(Step { own: Some(Box::new([was, is.clone()])), ..Step::named(name) });
        }
        is.is_some()
    }
    /// The area becomes work of the hand's own: its ground as `cast` has it (`Caster::alone`), what grew in it stands by itself.
    pub fn bake_area(&mut self, kinds: &Kinds, id: Id, cast: &Cast, name: &str) -> Vec<Change> {
        let from = self.history.done();
        let Some(area) = self.areas.remove(&id) else { return Vec::new() };
        let mut all: Vec<Change> = self.grown.iter().filter(|(_, (of, _))| *of == id).map(|(id, (_, thing))| Change { id: *id, was: Some(thing.clone()), is: None }).collect();
        let things: Vec<Thing> = all.iter().filter_map(|change| change.was.clone()).collect();
        self.grown.retain(|_, (of, _)| *of != id);
        let (relief, paint) = (std::mem::replace(&mut self.relief, cast.relief.clone()), std::mem::replace(&mut self.paint, cast.paint.clone()));
        let (land, dyes) = (self.relief.patches(&relief), self.paint.dyes(&paint));
        self.history.push(Step { land, paint: dyes, areas: vec![Remade { id, was: Some(area), is: None }], ..Step::named(name) });
        // both sides grew already: they are no pairs
        let new = self.step(kinds, name, |work| {
            things.into_iter().for_each(|thing| { work.add(Thing { pair: None, ..thing }); });
            Vec::new()
        });
        if let [first, second] = &mut self.history.steps[from..] {
            first.changes = std::mem::take(&mut second.changes);
            self.history.steps.pop();
            self.history.done -= 1;
        }
        all.extend(new);
        all
    }
    /// What grows in the areas is made again after an edit; what stays the same keeps its number. `caster`: as it cast this map last.
    /// `is_free`: whether something so wide may stand there, for all that is not of the areas.
    pub fn grow(&mut self, kinds: &Kinds, caster: &Caster, is_free: &dyn Fn(At, f64) -> bool) -> Vec<Change> {
        let key = |of: Id, thing: &Thing| {
            let (variation, scale) = if let What::Decor(decor) = &thing.what { (decor.variation, decor.scale.0) } else { (0, 0) };
            (of, thing.what.name().to_owned(), variation, scale, thing.at, thing.facing.raw())
        };
        let mut stood: HashMap<_, Vec<Id>> = HashMap::new();
        self.grown.iter().for_each(|(id, (of, thing))| stood.entry(key(*of, thing)).or_default().push(*id));
        let (mut new, mut changes) = (BTreeMap::new(), Vec::new());
        let clearing: Vec<_> = caster.areas().filter(|(_, laid)| laid.area.clears()).collect();
        for (of, laid) in caster.areas() {
            let by = laid.area.symmetry;
            for one in &laid.grown {
                let mut both = vec![one.thing.clone()];
                if by != Symmetry::None {
                    both.push(one.thing.clone().mirrored(kinds, by, self.middle));
                }
                for thing in both {
                    let at = thing.at.real();
                    let cleared = clearing.iter().any(|(other, over)| *other != of && (!laid.area.clears() || *other > of) && over.depth(at) > -one.wide);
                    if cleared || !is_free(thing.at, one.wide) {
                        continue;
                    }
                    match stood.get_mut(&key(of, &thing)).and_then(Vec::pop) {
                        Some(id) => drop(new.insert(id, (of, thing))),
                        None => {
                            let id = Id(self.next_grown);
                            self.next_grown = self.next_grown.checked_add(1).unwrap_or(GROWN);
                            changes.push(Change { id, was: None, is: Some(thing.clone()) });
                            new.insert(id, (of, thing));
                        }
                    }
                }
            }
        }
        for id in stood.into_values().flatten() {
            changes.push(Change { id, was: self.grown.get(&id).map(|grown| grown.1.clone()), is: None });
        }
        self.grown = new;
        changes
    }
    /// The steps done since there were so many are one.
    pub fn join_steps(&mut self, from: usize, name: &str) {
        self.history.join(from, name);
    }

    fn apply(&mut self, step: &Step) {
        step.land.iter().for_each(|patch| self.relief.put(patch.at, patch.is.as_ref()));
        step.paint.iter().for_each(|dye| self.paint.put(dye.at, dye.is.as_ref()));
        step.swaps.iter().for_each(|swap| drop(self.paint.swap(swap.place, swap.is.as_ref())));
        for bend in &step.lines {
            self.bend(bend.id, bend.is.clone());
        }
        for one in &step.areas {
            self.remake(one.id, one.is.clone());
        }
        if let Some(own) = &step.own {
            self.own = Some(own[1].clone());
        }
        for change in &step.changes {
            match &change.is {
                Some(thing) => self.things.insert(change.id, thing.clone()),
                None => self.things.remove(&change.id),
            };
        }
    }
    /// The changes as they have been done to the map: what is shown follows them.
    pub fn undo(&mut self) -> Vec<Change> {
        let Some(step) = self.history.back() else { return Vec::new() };
        self.apply(&step);
        step.changes
    }
    pub fn redo(&mut self) -> Vec<Change> {
        let Some(step) = self.history.again() else { return Vec::new() };
        self.apply(&step);
        step.changes
    }
    /// To where so many steps are done, as one change of each thing.
    pub fn go_to(&mut self, done: usize) -> Vec<Change> {
        let before = self.things.clone();
        while self.history.done > done {
            self.undo();
        }
        while self.history.done < done.min(self.history.steps.len()) {
            self.redo();
        }
        let ids: std::collections::BTreeSet<Id> = before.keys().chain(self.things.keys()).copied().collect();
        ids.into_iter().map(|id| Change { id, was: before.get(&id).cloned(), is: self.things.get(&id).cloned() }).filter(|c| c.was != c.is).collect()
    }
}
fn named(name: &str, ids: &[Id]) -> String {
    if ids.len() > 1 { format!("{name}: {}", ids.len()) } else { name.to_owned() }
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
