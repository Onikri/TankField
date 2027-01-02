//! What the user made of the ground: how much higher or lower a corner of a cell is than on the ground below, and where one cannot walk any more
//! or can again. Only what differs is kept, in squares of eight by eight.
//!
//! Measured on the fifteen maps of the game (`t3SyncHeightMap`, `CellAttribute_Pnp`, 26.12.2026): the ground lies at 8, what is walked on goes to
//! about 10.3, the deepest and the highest places are -4.08 and 12.13. The path grid does not look at heights (0xb63bc0 takes the levels of the
//! cliffs and the attributes): a steep side stops nobody until it is shut.
use crate::area::Net;
use crate::cliffs::{self, Ledge};
use crate::lines::smooth;
use crate::place::{At, Symmetry, ONE};
use crate::ramps::{Level, Ramp};
use crate::sculpt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A height is so many parts of a cell, as in `t3SyncHeightMap`.
pub const PARTS: i32 = 256;
/// The lowest and the highest ground of the game's own maps, in whole cells.
pub const LOWEST: i32 = -4 * PARTS;
pub const HIGHEST: i32 = 12 * PARTS;
const SIDE: i32 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Pass {
    /// As the ground below has it.
    #[default]
    Own = 0,
    Shut = 1,
    Open = 2,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(into = "Text", try_from = "Text")]
pub struct Square {
    /// Of the corners at the lower left of its cells, row by row from below.
    heights: [i16; 64],
    pass: [Pass; 64],
    /// Of its corners of the cliffs' cells, four by four.
    ledges: [Ledge; 16],
    /// The slopes whose upper edge has its middle here.
    ramps: Vec<Ramp>,
}
impl Default for Square {
    fn default() -> Self {
        Self { heights: [0; 64], pass: [Pass::Own; 64], ledges: [Ledge::default(); 16], ramps: Vec::new() }
    }
}
/// As it stands in the file: one line for the heights, one for the ways.
#[derive(Serialize, Deserialize)]
struct Text {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    heights: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pass: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    cliffs: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ramps: Vec<String>,
}
impl From<Square> for Text {
    fn from(square: Square) -> Self {
        let heights = if square.heights == [0; 64] { String::new() } else { square.heights.map(|h| h.to_string()).join(" ") };
        let pass = if square.pass == [Pass::Own; 64] { String::new() } else { square.pass.iter().map(|p| ['.', '#', 'o'][*p as usize]).collect() };
        let cliffs = if square.ledges == [Ledge::default(); 16] { String::new() } else { square.ledges.iter().map(|ledge| ledge.sign()).collect() };
        Self { heights, pass, cliffs, ramps: square.ramps.iter().map(Ramp::text).collect() }
    }
}
impl TryFrom<Text> for Square {
    type Error = String;
    fn try_from(text: Text) -> Result<Self, String> {
        let mut square = Self::default();
        if !text.heights.is_empty() {
            let all: Vec<i16> = text.heights.split_whitespace().map(|h| h.parse().map_err(|_| format!("высота «{h}»"))).collect::<Result<_, _>>()?;
            square.heights = all.try_into().map_err(|_| "в квадрате земли не 64 высоты")?;
        }
        if !text.pass.is_empty() {
            let of = |c| match c { '.' => Ok(Pass::Own), '#' => Ok(Pass::Shut), 'o' => Ok(Pass::Open), _ => Err(format!("проход «{c}»")) };
            let all: Vec<Pass> = text.pass.chars().map(of).collect::<Result<_, _>>()?;
            square.pass = all.try_into().map_err(|_| "в квадрате земли не 64 клетки")?;
        }
        if !text.cliffs.is_empty() {
            let all: Vec<Ledge> = text.cliffs.chars().map(|c| Ledge::of(c).ok_or_else(|| format!("утёс «{c}»"))).collect::<Result<_, _>>()?;
            square.ledges = all.try_into().map_err(|_| "в квадрате земли не 16 углов утёсов")?;
        }
        square.ramps = text.ramps.iter().map(|one| Ramp::read(one)).collect::<Result<_, _>>()?;
        Ok(square)
    }
}

/// One square before and after a stroke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub at: [i32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Square>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Square>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Relief(BTreeMap<[i32; 2], Square>);

fn split(x: i32, y: i32) -> ([i32; 2], usize) {
    ([x.div_euclid(SIDE), y.div_euclid(SIDE)], (y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize)
}
fn ledge_at(x: i32, y: i32) -> usize {
    (y.rem_euclid(SIDE) / cliffs::WIDE * (SIDE / cliffs::WIDE) + x.rem_euclid(SIDE) / cliffs::WIDE) as usize
}
impl Relief {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// How much higher the corner is than on the ground below.
    pub fn height(&self, x: i32, y: i32) -> i32 {
        let (at, k) = split(x, y);
        self.0.get(&at).map_or(0, |square| square.heights[k].into())
    }
    /// The cell whose lower left corner is there.
    pub fn pass(&self, x: i32, y: i32) -> Pass {
        let (at, k) = split(x, y);
        self.0.get(&at).map_or(Pass::Own, |square| square.pass[k])
    }
    fn change(&mut self, x: i32, y: i32, how: impl FnOnce(&mut Square, usize)) {
        let (at, k) = split(x, y);
        let square = self.0.entry(at).or_default();
        how(square, k);
        if *square == Square::default() {
            self.0.remove(&at);
        }
    }
    pub(crate) fn set_height(&mut self, x: i32, y: i32, height: i32) {
        self.change(x, y, |square, k| square.heights[k] = height.clamp(i16::MIN.into(), i16::MAX.into()) as i16);
    }
    pub(crate) fn set_pass(&mut self, x: i32, y: i32, pass: Pass) {
        self.change(x, y, |square, k| square.pass[k] = pass);
    }
    /// What was made of a corner of the cliffs' cells: both numbers are even.
    pub fn ledge(&self, x: i32, y: i32) -> Ledge {
        let ([i, j], _) = split(x, y);
        self.0.get(&[i, j]).map_or(Ledge::default(), |square| square.ledges[ledge_at(x, y)])
    }
    pub(crate) fn set_ledge(&mut self, x: i32, y: i32, ledge: Ledge) {
        self.change(x, y, |square, _| square.ledges[ledge_at(x, y)] = ledge);
    }
    pub fn ramps(&self) -> impl Iterator<Item = &Ramp> {
        self.0.values().flat_map(|square| &square.ramps)
    }
    pub(crate) fn add_ramp(&mut self, ramp: Ramp) {
        let [x, y] = ramp.at;
        self.change(x, y, |square, _| square.ramps.push(ramp));
    }
    pub(crate) fn drop_ramps(&mut self, is_one: &dyn Fn(&Ramp) -> bool) {
        let all: Vec<Ramp> = self.ramps().filter(|ramp| is_one(ramp)).copied().collect();
        for ramp in all {
            self.change(ramp.at[0], ramp.at[1], |square, _| square.ramps.retain(|one| *one != ramp));
        }
    }
    /// Which of the heights a corner stands on with what was made of it; `below`: on the ground below.
    pub fn level(&self, below: Level, x: i32, y: i32) -> Option<u8> {
        below(x, y).map(|is| self.ledge(x, y).level().unwrap_or(is))
    }
    /// The slopes that would be made at a place: the one that fits, and the same on the other side.
    pub fn fit(&self, below: Level, place: [f64; 2], wide: i32, is_made: bool, symmetry: Symmetry, middle: At) -> Vec<Ramp> {
        let level = |x: i32, y: i32| self.level(below, x, y);
        let taken: BTreeSet<[i32; 2]> = self.ramps().filter(|ramp| ramp.stands(&level)).flat_map(Ramp::under).collect();
        let Some(one) = Ramp::fit(&level, &|at| !taken.contains(&at), place, wide, is_made) else { return Vec::new() };
        let under = one.under();
        let other = one.mirrored(symmetry, middle).filter(|other| symmetry != Symmetry::None && other.stands(&level) && other.under().iter().all(|at| !taken.contains(at) && !under.contains(at)));
        std::iter::once(one).chain(other).collect()
    }
    /// All of them that are not the ground's own, halved.
    pub fn ledges(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        const EACH: i32 = SIDE / cliffs::WIDE;
        self.0.iter().flat_map(|([x, y], square)| (0..16).filter(|k| square.ledges[*k].level().is_some()).map(move |k| [x * EACH + k as i32 % EACH, y * EACH + k as i32 / EACH]))
    }
    /// The corners and cells of squares that are not the same in the other one: left, bottom, right, top of each.
    pub fn differs(&self, other: &Self) -> Vec<[i32; 4]> {
        self.patches(other).into_iter().map(|patch| patch.at.map(|k| k * SIDE)).map(|[x, y]| [x, y, x + SIDE, y + SIDE]).collect()
    }
    /// From the other one to this one.
    pub(crate) fn patches(&self, was: &Self) -> Vec<Patch> {
        let all: BTreeSet<[i32; 2]> = self.0.keys().chain(was.0.keys()).copied().collect();
        all.into_iter().map(|at| Patch { at, was: was.0.get(&at).cloned(), is: self.0.get(&at).cloned() }).filter(|patch| patch.was != patch.is).collect()
    }
    pub(crate) fn put(&mut self, at: [i32; 2], square: Option<&Square>) {
        match square {
            Some(square) => drop(self.0.insert(at, square.clone())),
            None => drop(self.0.remove(&at)),
        }
    }
    pub(crate) fn at(&self, at: [i32; 2]) -> Option<&Square> {
        self.0.get(&at)
    }
    pub(crate) fn all(&self) -> Vec<Patch> {
        self.patches(&Self::default())
    }
}

/// What a stroke does to the ground under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// By so many parts where the brush is whole; below 0: lower.
    Raise(i32),
    /// Nearer to this height, by so many of 256.
    Level { to: i32, by: i32 },
    /// Nearer to what lies around, by so many of 256.
    Smooth(i32),
    /// A step: all of it at this height, its sides steep and shut.
    Step(i32),
    /// The corners of the cliffs' cells onto one of the game's heights: sheer walls around.
    Cliff(Ledge),
    Pass(Pass),
    /// Hills of noise, by so many parts at the most; so many cells wide.
    Rough { by: i32, size: i32, seed: u32 },
    /// Rain and slides over what is there, so strong of 256.
    Wear(i32),
    /// Onto steps so high, by so many of 256.
    Terrace { step: i32, by: i32 },
    /// A bowl with a rim, so many parts from the one to the other; below 0: a mound with a ditch around it.
    Crater(i32),
    /// Back to the ground below.
    Restore,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub does: Does,
    /// 1/4096 of a cell.
    pub radius: i32,
    /// How much of the radius grows weaker, 0 to 256.
    pub soft: i32,
}
/// The ground below, asked for its height at a corner in 1/256; None: that is not the map any more.
pub type Below<'a> = &'a dyn Fn(i32, i32) -> Option<i32>;

/// One stroke, from the press until the button goes up.
#[derive(Clone, Debug, Default)]
pub struct Stroke {
    pub(crate) before: Relief,
    /// The corners a step has taken.
    taken: BTreeSet<[i32; 2]>,
    /// So many times the brush was there: no two rains are the same.
    dabs: u32,
}
impl Stroke {
    pub fn new(before: &Relief) -> Self {
        Self { before: before.clone(), taken: BTreeSet::new(), dabs: 0 }
    }
}

/// 256 inside, 0 at the rim, without a kink at either end. The distances are squared and whole, so that a place and its mirrored one get the same.
fn weight(square: i64, radius: i64, soft: i32) -> i32 {
    if square > radius * radius {
        return 0;
    }
    let far = (square as f64).sqrt() / radius.max(1) as f64;
    let inner = 1.0 - f64::from(soft.clamp(0, 256)) / 256.0;
    if far <= inner {
        return 256;
    }
    let t = ((1.0 - far) / (1.0 - inner)).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t) * 256.0).round() as i32
}
fn far(from: At, [x, y]: [i64; 2]) -> i64 {
    let (x, y) = (x - i64::from(from.x.0), y - i64::from(from.y.0));
    x * x + y * y
}
fn toward(now: i32, to: i32, part: i32) -> i32 {
    // to the nearer whole number, and not less than one part: a weak brush comes to its end too
    let step = (to - now) * part;
    now + if step == 0 { 0 } else if step.abs() < 256 { step.signum() } else { (f64::from(step) / 256.0).round() as i32 }
}

impl Relief {
    /// Every place of the brush on the map: with the other side's, when the sides are the same.
    fn places(at: At, symmetry: Symmetry, middle: At) -> Vec<At> {
        let other = symmetry.place(at, middle);
        if symmetry == Symmetry::None || other == at { vec![at] } else { vec![at, other] }
    }
    fn around(places: &[At], radius: i32) -> impl Iterator<Item = [i32; 2]> {
        let reach = radius / ONE + 2;
        let all: BTreeSet<[i32; 2]> = places.iter().flat_map(|at| {
            let (x, y) = (at.x.0.div_euclid(ONE), at.y.0.div_euclid(ONE));
            (y - reach..=y + reach).flat_map(move |y| (x - reach..=x + reach).map(move |x| [x, y]))
        }).collect();
        all.into_iter()
    }
    /// The brush once at a place.
    pub fn dab(&mut self, stroke: &mut Stroke, brush: Brush, at: At, symmetry: Symmetry, middle: At, below: Below) {
        let places = Self::places(at, symmetry, middle);
        let radius = i64::from(brush.radius.max(ONE / 2));
        let corner = |[x, y]: [i32; 2]| [x, y].map(|k| i64::from(k) * i64::from(ONE));
        let of = |place: [i64; 2]| places.iter().map(|at| weight(far(*at, place), radius, brush.soft)).max().unwrap_or(0);
        let there: Vec<[i32; 2]> = Self::around(&places, radius as i32).collect();
        let old = self.clone();
        let total = |x: i32, y: i32| below(x, y).map(|h| h + old.height(x, y));
        let is_cell = |x: i32, y: i32| [[0, 0], [1, 0], [0, 1], [1, 1]].iter().all(|[i, j]| below(x + i, y + j).is_some());
        let cells = |set: &mut dyn FnMut(i32, i32)| {
            for [x, y] in &there {
                let half = i64::from(ONE / 2);
                let place = corner([*x, *y]).map(|k| k + half);
                if places.iter().any(|at| far(*at, place) <= radius * radius) && is_cell(*x, *y) {
                    set(*x, *y);
                }
            }
        };
        match brush.does {
            Does::Cliff(ledge) => {
                let is_even = |[x, y]: &[i32; 2]| x.rem_euclid(cliffs::WIDE) == 0 && y.rem_euclid(cliffs::WIDE) == 0;
                // not less than one of them, however thin the brush is
                let radius = radius.max(i64::from(ONE) * 3 / 2);
                there.iter().filter(|at| is_even(at) && far_in(&places, corner(**at), radius) && below(at[0], at[1]).is_some()).for_each(|[x, y]| self.set_ledge(*x, *y, ledge));
            }
            Does::Pass(pass) => cells(&mut |x, y| self.set_pass(x, y, pass)),
            Does::Restore => {
                there.iter().filter(|at| of(corner(**at)) > 0).for_each(|[x, y]| {
                    self.set_height(*x, *y, 0);
                    if x.rem_euclid(cliffs::WIDE) == 0 && y.rem_euclid(cliffs::WIDE) == 0 {
                        self.set_ledge(*x, *y, Ledge::default());
                    }
                });
                cells(&mut |x, y| self.set_pass(x, y, Pass::Own));
                self.drop_ramps(&|ramp| places.iter().any(|at| ramp.is_at(at.real(), 0.0)));
            }
            Does::Step(to) => {
                let new: Vec<[i32; 2]> = there.iter().copied().filter(|at| far_in(&places, corner(*at), radius) && below(at[0], at[1]).is_some()).collect();
                for [x, y] in &new {
                    self.set_height(*x, *y, to.clamp(LOWEST, HIGHEST) - below(*x, *y).unwrap_or(to));
                }
                stroke.taken.extend(new);
                // a cell that is partly in it is its side
                for [x, y] in there {
                    let inside = [[0, 0], [1, 0], [0, 1], [1, 1]].iter().filter(|[i, j]| stroke.taken.contains(&[x + i, y + j])).count();
                    let level = |i: i32, j: i32| below(x + i, y + j).map(|h| h + self.height(x + i, y + j));
                    let is_flat = level(0, 0) == level(1, 0) && level(0, 1) == level(1, 1) && level(0, 0) == level(0, 1);
                    match inside {
                        0 => {}
                        // inside, or beside another part of the same height that was made before: the way is as it was
                        4 => self.set_pass(x, y, if stroke.before.pass(x, y) == Pass::Shut { Pass::Own } else { stroke.before.pass(x, y) }),
                        _ if is_flat => self.set_pass(x, y, if stroke.before.pass(x, y) == Pass::Shut { Pass::Own } else { stroke.before.pass(x, y) }),
                        _ if is_cell(x, y) => self.set_pass(x, y, Pass::Shut),
                        _ => {}
                    }
                }
            }
            Does::Rough { .. } | Does::Wear(_) | Does::Crater(_) => {
                stroke.dabs += 1;
                // the first side alone is reckoned, the other one asks it for its own places
                let first = places[0];
                let washed = if let Does::Wear(by) = brush.does { Self::washed(first, radius, by, stroke.dabs, &total) } else { None };
                let value = |place: [f64; 2]| match brush.does {
                    Does::Rough { by, size, seed } => f64::from(by) * sculpt::rough(place, f64::from(size.max(1)), seed),
                    Does::Crater(by) => {
                        let [x, y] = first.real();
                        let far = (place[0] - x).hypot(place[1] - y) * f64::from(ONE) / radius as f64;
                        // the rim stands at two thirds of the way
                        f64::from(by) * if far < 0.68 { (far / 0.68).powi(2) * 1.4 - 1.0 } else { 0.4 * (1.0 - smooth((far - 0.68) / 0.32)) }
                    }
                    _ => washed.as_ref().map_or(0.0, |off| off.at(place)),
                };
                let whole = matches!(brush.does, Does::Crater(_));
                for [x, y] in there {
                    let place = corner([x, y]);
                    let each = places.iter().enumerate().map(|(k, at)| {
                        let own = if k == 0 { [x, y].map(f64::from) } else { symmetry.place(At::raw(place[0] as i32, place[1] as i32), middle).real() };
                        (weight(far(*at, place), radius, if whole { 0 } else { brush.soft }), own)
                    }).filter(|one| one.0 > 0).map(|(part, own)| (part, value(own)));
                    let (Some((part, by)), Some(now)) = (sculpt::mixed(each), total(x, y)) else { continue };
                    let new = now + (by * f64::from(part) / 256.0).round() as i32;
                    self.set_height(x, y, new.clamp(LOWEST.min(now), HIGHEST.max(now)) - (now - old.height(x, y)));
                }
            }
            does => {
                for [x, y] in there {
                    let part = of(corner([x, y]));
                    let Some(now) = total(x, y).filter(|_| part > 0) else { continue };
                    let new = match does {
                        Does::Raise(by) => now + (f64::from(by * part) / 256.0).round() as i32,
                        Does::Level { to, by } => toward(now, to, by * part / 256),
                        Does::Smooth(by) => {
                            let near: Vec<i32> = (-1..=1).flat_map(|j| (-1..=1).map(move |i| [i, j])).filter_map(|[i, j]| total(x + i, y + j)).collect();
                            let mean = (f64::from(near.iter().sum::<i32>()) / near.len() as f64).round() as i32;
                            toward(now, mean, by * part / 256)
                        }
                        Does::Terrace { step, by } => toward(now, sculpt::terrace(f64::from(now), f64::from(step.max(16))).round() as i32, by * part / 256),
                        _ => now,
                    };
                    // the ground's own height may lie beyond: it is not pulled in, it only goes no further
                    let new = new.clamp(LOWEST.min(now), HIGHEST.max(now));
                    self.set_height(x, y, new - (now - old.height(x, y)));
                }
            }
        }
    }
    /// What one shower makes of the ground around a place: how much each corner has gone up or down, in parts.
    fn washed(at: At, radius: i64, by: i32, salt: u32, total: &dyn Fn(i32, i32) -> Option<i32>) -> Option<Net> {
        let reach = radius as i32 / ONE + 4;
        let [left, bottom] = [at.x.0, at.y.0].map(|k| k.div_euclid(ONE) - reach);
        let plain = total(at.x.0.div_euclid(ONE), at.y.0.div_euclid(ONE))?;
        let empty = Net::new([left, bottom], 2 * reach + 1, 2 * reach + 1);
        let was = empty.of(|[x, y], _| f64::from(total(x as i32, y as i32).unwrap_or(plain)) / f64::from(PARTS));
        let [x, y] = at.real();
        let may: Vec<f64> = (0..was.all.len()).map(|k| was.place(k)).map(|place| if (place[0] - x).hypot(place[1] - y) * f64::from(ONE) <= radius as f64 + f64::from(ONE) { 1.0 } else { 0.0 }).collect();
        let mut now = empty.of(|_, k| was.all[k]);
        let much = f64::from(by) / 256.0;
        sculpt::wash(&mut now, &may, much * 0.01, u64::from(salt).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        sculpt::slide_once(&mut now, &may, much);
        Some(empty.of(|_, k| (now.all[k] - was.all[k]) * f64::from(PARTS)))
    }
    /// A ridge from one place to another, its crest so many parts high and never quite the same; below 0: a gorge. Its ends run out.
    pub fn ridge(&mut self, brush: Brush, by: i32, from: At, to: At, seed: u32, symmetry: Symmetry, middle: At, below: Below) {
        let ([ax, ay], [bx, by_]) = (from.real(), to.real());
        let (dx, dy, radius) = (bx - ax, by_ - ay, f64::from(brush.radius.max(ONE)) / f64::from(ONE));
        let long = (dx * dx + dy * dy).max(1e-9);
        // 0 to 1 at a place of the first side
        let strength = |[x, y]: [f64; 2]| {
            let bend = sculpt::rough([x, y], (radius * 1.6).max(3.0), seed) * radius * 0.35;
            let long_one = long.sqrt();
            let along = ((x - ax) * dx + (y - ay) * dy) / long;
            let aside = ((x - ax) * dy - (y - ay) * dx) / long_one + bend;
            let past = ((along - along.clamp(0.0, 1.0)) * long_one).abs();
            let near = 1.0 - (aside.hypot(past) / radius).min(1.0);
            // a crest, not a loaf: straight sides, only its foot is soft
            let side = near * near * (1.6 - 0.6 * near);
            side * (0.85 + 0.25 * sculpt::rough([x + 91.0, y], (radius * 0.9).max(2.0), seed ^ 5))
        };
        let reach = radius.ceil() as i32 + 1;
        let mut there: BTreeSet<[i32; 2]> = BTreeSet::new();
        let sides = |a: f64, b: f64| (a.min(b).floor() as i32 - reach)..=(a.max(b).ceil() as i32 + reach);
        for (a, b) in [(from, to), (symmetry.place(from, middle), symmetry.place(to, middle))] {
            let ([ax, ay], [bx, by]) = (a.real(), b.real());
            sides(ay, by).for_each(|y| there.extend(sides(ax, bx).map(|x| [x, y])));
        }
        for [x, y] in there {
            let Some(below) = below(x, y) else { continue };
            let mut part = strength([x, y].map(f64::from));
            if symmetry != Symmetry::None {
                part = part.max(strength(symmetry.place(At::of(f64::from(x), f64::from(y)), middle).real()));
            }
            let now = below + self.height(x, y);
            let new = now + (f64::from(by) * part).round() as i32;
            if new != now {
                self.set_height(x, y, new.clamp(LOWEST.min(now), HIGHEST.max(now)) - below);
            }
        }
    }
    /// A slope from one place to another, as high at its ends as the ground is there now; what was shut under it is open again.
    pub fn slope(&mut self, brush: Brush, from: At, to: At, symmetry: Symmetry, middle: At, below: Below) {
        let mut ways = vec![(from, to)];
        let other = (symmetry.place(from, middle), symmetry.place(to, middle));
        if symmetry != Symmetry::None && other != ways[0] {
            ways.push(other);
        }
        let old = self.clone();
        let total = |x: i32, y: i32| below(x, y).map(|h| h + old.height(x, y));
        // between the corners as the ground lies there
        let height = |at: At| {
            let (x, y) = (at.x.0.div_euclid(ONE), at.y.0.div_euclid(ONE));
            let (u, v) = (f64::from(at.x.0.rem_euclid(ONE)) / f64::from(ONE), f64::from(at.y.0.rem_euclid(ONE)) / f64::from(ONE));
            let of = |i, j| total(x + i, y + j).or_else(|| total(x, y)).map(f64::from);
            Some((of(0, 0)? * (1.0 - u) + of(1, 0)? * u) * (1.0 - v) + (of(0, 1)? * (1.0 - u) + of(1, 1)? * u) * v)
        };
        let radius = i64::from(brush.radius.max(ONE / 2));
        // where the two cross, the stronger one counts, and of two alike the higher: so neither side goes before the other
        let mut made: BTreeMap<[i32; 2], (i32, i32)> = BTreeMap::new();
        for (a, b) in ways {
            let (Some(low), Some(high)) = (height(a), height(b)) else { continue };
            let [ax, ay] = [f64::from(a.x.0), f64::from(a.y.0)];
            let [dx, dy] = [f64::from(b.x.0) - ax, f64::from(b.y.0) - ay];
            let long = dx * dx + dy * dy;
            if long < f64::from(ONE) * f64::from(ONE) {
                continue;
            }
            let reach = radius as i32 / ONE + 2;
            let of = |p: i32, q: i32| (p.min(q).div_euclid(ONE) - reach)..=(p.max(q).div_euclid(ONE) + reach);
            // how far along it a place lies, and how far beside it, squared
            let where_is = |x: f64, y: f64| {
                let along = ((x - ax) * dx + (y - ay) * dy) / long;
                let near = along.clamp(0.0, 1.0);
                let (i, j) = (x - ax - dx * near, y - ay - dy * near);
                (along, (i * i + j * j).round() as i64)
            };
            for y in of(a.y.0, b.y.0) {
                for x in of(a.x.0, b.x.0) {
                    let (along, square) = where_is(f64::from(x) * f64::from(ONE), f64::from(y) * f64::from(ONE));
                    let part = weight(square, radius, brush.soft);
                    if let Some(now) = total(x, y).filter(|_| part > 0 && (0.0..=1.0).contains(&along)) {
                        let new = (part, toward(now, (low + (high - low) * along).round() as i32, part) - (now - old.height(x, y)));
                        made.entry([x, y]).and_modify(|one| *one = (*one).max(new)).or_insert(new);
                    }
                    let (along, square) = where_is((f64::from(x) + 0.5) * f64::from(ONE), (f64::from(y) + 0.5) * f64::from(ONE));
                    let inner = radius - radius * i64::from(brush.soft.clamp(0, 256)) / 512;
                    if (0.0..=1.0).contains(&along) && square <= inner * inner && self.pass(x, y) == Pass::Shut {
                        self.set_pass(x, y, Pass::Own);
                    }
                }
            }
        }
        made.into_iter().for_each(|([x, y], (_, height))| self.set_height(x, y, height));
    }
}
fn far_in(places: &[At], place: [i64; 2], radius: i64) -> bool {
    places.iter().any(|at| far(*at, place) <= radius * radius)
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
