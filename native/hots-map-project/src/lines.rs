//! Roads and rivers as lines one can move later. They lie over the ground and over what the user made of it by hand: neither is changed by them, so where a
//! line goes away everything is as it was. `Caster` makes of the hand's work and the lines what the engine's map is built with.
//!
//! Measured on the fifteen maps of the game (`t3Water`, `CWater`, 27.12.2026): a water has one height, 7.1 to 7.5 where the ground lies at 8; it lies in
//! rectangles of whole blocks of eight cells, no block has two, and one sees it wherever the ground in them is lower. Nine of ten cells under it are shut.
use crate::{
    area::{Area, Laid, Walls},
    cliffs::{Cliffs, WIDE},
    paint::{parts, whole, Coat, Paint, Sets, BLOCK, POINTS, SIDE, WHOLE},
    place::{At, Fixed, Symmetry},
    project::{Id, Project},
    relief::{Below, Pass, Relief, HIGHEST, LOWEST, PARTS},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Course {
    #[default]
    Road,
    River,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub course: Course,
    /// Two at least.
    pub points: Vec<At>,
    /// Bent through its points, or straight from one to the next.
    pub is_bent: bool,
    /// Cells from side to side; of a river: of its water.
    pub width: Fixed,
    /// So many cells its sides take to become the ground beside: a road's edge, a river's bank.
    pub soft: Fixed,
    /// So far, in cells, its edge goes out and in.
    pub rough: Fixed,
    /// By its name in the game's data; of a river: its bed. Empty: the paint stays.
    pub texture: String,
    /// The strip along a river's water; empty: none.
    pub shore: String,
    /// The ground under a road is level from side to side and has no steps along it.
    pub is_level: bool,
    /// Of a river: the height of its water, how deep it is in the middle, how it looks (CWater).
    pub surface: Fixed,
    pub depth: Fixed,
    pub water: String,
    /// One cannot walk through the river; where a road crosses it there is a ford all the same.
    pub is_shut: bool,
    /// The troops of both sides walk along this road, from core to core: only on a map of one's own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_lane: bool,
    /// The same on the map's other side.
    pub symmetry: Symmetry,
}
impl Default for Line {
    fn default() -> Self {
        Self::new(Course::Road)
    }
}
impl Line {
    pub fn new(course: Course) -> Self {
        let is_road = course == Course::Road;
        Self {
            course,
            points: Vec::new(),
            is_bent: true,
            width: Fixed::of(if is_road { 5.0 } else { 10.0 }),
            soft: Fixed::of(if is_road { 1.0 } else { 3.0 }),
            rough: Fixed::of(if is_road { 0.3 } else { 0.6 }),
            texture: String::new(),
            shore: String::new(),
            is_level: is_road,
            surface: Fixed::of(7.5),
            depth: Fixed::of(1.0),
            water: String::new(),
            is_shut: true,
            is_lane: false,
            symmetry: Symmetry::None,
        }
    }
    fn half(&self) -> f64 {
        (self.width.real() / 2.0).max(0.25)
    }
    fn soft(&self) -> f64 {
        self.soft.real().max(0.0)
    }
    /// Further from its middle nothing of it is.
    fn reach(&self) -> f64 {
        self.half() + self.soft() + self.rough.real().max(0.0) + 1.5
    }
    /// The way through its points, half a cell from one place to the next.
    pub fn way(&self) -> Vec<[f64; 2]> {
        let mut points: Vec<[f64; 2]> = self.points.iter().map(|at| at.real()).collect();
        points.dedup();
        let Some(first) = points.first().copied() else { return Vec::new() };
        let mut way = vec![first];
        for k in 1..points.len() {
            let (b, c) = (points[k - 1], points[k]);
            let steps = (far(b, c) * 2.0).ceil().max(1.0) as usize;
            // the ends go on straight
            let a = if k >= 2 { points[k - 2] } else { [2.0 * b[0] - c[0], 2.0 * b[1] - c[1]] };
            let d = points.get(k + 1).copied().unwrap_or([2.0 * c[0] - b[0], 2.0 * c[1] - b[1]]);
            for step in 1..=steps {
                let t = step as f64 / steps as f64;
                way.push(if self.is_bent { bend([a, b, c, d], t) } else { [b[0] + (c[0] - b[0]) * t, b[1] + (c[1] - b[1]) * t] });
            }
        }
        way
    }
    /// How far the middle of the line is from a place, in cells, and the number of the line's point the nearest stretch goes to.
    pub fn from(&self, at: At) -> Option<(f64, usize)> {
        let at = at.real();
        let way = self.way();
        let (k, near) = way.iter().map(|place| far(*place, at)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let mut points: Vec<[f64; 2]> = self.points.iter().map(|at| at.real()).collect();
        points.dedup();
        let mut passed = 0;
        for next in 1..points.len() {
            passed += (far(points[next - 1], points[next]) * 2.0).ceil().max(1.0) as usize;
            if k <= passed {
                return Some((near, next));
            }
        }
        Some((near, self.points.len().saturating_sub(1)))
    }
}
pub(crate) fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
/// Catmull and Rom's curve from the second place to the third, its knots by the roots of the distances: it makes no loops.
pub(crate) fn bend([a, b, c, d]: [[f64; 2]; 4], t: f64) -> [f64; 2] {
    let knot = |from: f64, a, b| from + far(a, b).sqrt().max(1e-4);
    let (t0, t1) = (0.0, knot(0.0, a, b));
    let t2 = knot(t1, b, c);
    let t3 = knot(t2, c, d);
    let t = t1 + (t2 - t1) * t;
    let mix = |p: [f64; 2], q: [f64; 2], from: f64, to: f64| [0, 1].map(|k| (p[k] * (to - t) + q[k] * (t - from)) / (to - from));
    let (p, q, r) = (mix(a, b, t0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
    mix(mix(p, q, t0, t2), mix(q, r, t1, t3), t1, t2)
}
pub(crate) fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// From -1 to 1, about two cells from hill to hill; the same place always gets the same.
fn noise([x, y]: [f64; 2]) -> f64 {
    let (x, y) = (x / 1.7, y / 1.7);
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (smooth(x - i), smooth(y - j));
    let at = |i: f64, j: f64| {
        let mut h = (i as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (j as i64 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
        h = (h ^ h >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        ((h ^ h >> 32) & 0xffff) as f64 / 32767.5 - 1.0
    };
    (at(i, j) * (1.0 - u) + at(i + 1.0, j) * u) * (1.0 - v) + (at(i, j + 1.0) * (1.0 - u) + at(i + 1.0, j + 1.0) * u) * v
}

/// The line on one of the map's sides, asked for what is near.
struct Track {
    way: Vec<[f64; 2]>,
    /// The stretches that reach into a block, by the number of the place they begin at.
    near: BTreeMap<[i32; 2], Vec<usize>>,
    /// For each cell the line reaches: those of them one of which is the nearest from anywhere in it.
    cells: HashMap<[i32; 2], Vec<usize>>,
}
fn along([x, y]: [f64; 2], [ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> (f64, f64) {
    let (dx, dy) = (bx - ax, by - ay);
    let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    ((x - ax - dx * along).hypot(y - ay - dy * along), along)
}
impl Track {
    fn new(way: Vec<[f64; 2]>, reach: f64) -> Self {
        let mut near: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
        for (k, pair) in way.windows(2).enumerate() {
            let of = |axis: usize| {
                let (low, high) = (pair[0][axis].min(pair[1][axis]) - reach, pair[0][axis].max(pair[1][axis]) + reach);
                (low / f64::from(BLOCK)).floor() as i32..=(high / f64::from(BLOCK)).floor() as i32
            };
            for y in of(1) {
                of(0).for_each(|x| near.entry([x, y]).or_default().push(k));
            }
        }
        // from a cell's middle to its corner
        const CORNER: f64 = 0.7072;
        let mut cells = HashMap::new();
        for ([left, bottom], all) in &near {
            for k in 0..BLOCK * BLOCK {
                let cell = [left * BLOCK + k % BLOCK, bottom * BLOCK + k / BLOCK];
                let middle = cell.map(|k| f64::from(k) + 0.5);
                let far: Vec<f64> = all.iter().map(|k| along(middle, way[*k], way[*k + 1]).0).collect();
                let least = far.iter().copied().fold(f64::MAX, f64::min);
                if least <= reach + CORNER {
                    cells.insert(cell, all.iter().zip(far).filter(|(_, far)| *far <= least + 2.0 * CORNER).map(|(k, _)| *k).collect());
                }
            }
        }
        Self { way, near, cells }
    }
    /// How far it is, and where along the way; none: further than the line reaches.
    fn at(&self, place: [f64; 2]) -> Option<(f64, f64)> {
        let ways = self.cells.get(&place.map(|k| k.floor() as i32))?.iter().map(|k| {
            let (far, along) = along(place, self.way[*k], self.way[*k + 1]);
            (far, *k as f64 + along)
        });
        ways.min_by(|a, b| a.0.total_cmp(&b.0))
    }
}
type Cover = BTreeMap<[i32; 2], Box<[u8]>>;
/// Textures by their names, one laid over the other.
type Covers = Arc<Vec<(String, Cover)>>;
/// What a line is by itself, whatever lies under it: kept while the line stays the same.
struct Shaped {
    line: Line,
    middle: At,
    tracks: Vec<Track>,
    /// How strong its shore and its texture are at the points of the paint, 0 to 255.
    covers: Covers,
}
struct Near {
    /// Without the roughness of the edge.
    plain: f64,
    far: f64,
    track: usize,
    along: f64,
}
impl Shaped {
    fn new(line: &Line, middle: At) -> Self {
        let own = line.way();
        let mut ways = vec![own.clone()];
        if line.symmetry != Symmetry::None {
            let other: Vec<[f64; 2]> = own.iter().map(|[x, y]| line.symmetry.place(At::of(*x, *y), middle).real()).collect();
            ways.push(other);
        }
        let tracks = ways.into_iter().filter(|way| way.len() > 1).map(|way| Track::new(way, line.reach())).collect();
        let mut shaped = Self { line: line.clone(), middle, tracks, covers: Covers::default() };
        let (half, soft, is_road) = (line.half(), line.soft(), line.course == Course::Road);
        let edge = soft.max(0.125);
        let body = |far: f64| if is_road { smooth((half + edge / 2.0 - far) / edge) } else { smooth((half + 0.1 - far) / 0.8) };
        let shore = |far: f64| smooth((half + 1.0 + soft / 2.0 - far) / (soft / 2.0).max(0.5));
        let has = [!is_road && !line.shore.is_empty(), !line.texture.is_empty()];
        let mut all = [Cover::new(), Cover::new()];
        for block in shaped.blocks() {
            let mut covers = [vec![0u8; (SIDE * SIDE) as usize], vec![0u8; (SIDE * SIDE) as usize]];
            for k in 0..SIDE * SIDE {
                let place = [block[0] * SIDE + k % SIDE, block[1] * SIDE + k / SIDE].map(|k| (f64::from(k) + 0.5) / f64::from(POINTS));
                let Some(near) = shaped.near(place) else { continue };
                covers[0][k as usize] = (shore(near.far) * 255.0).round() as u8;
                covers[1][k as usize] = (body(near.far) * 255.0).round() as u8;
            }
            for ((cover, has), into) in covers.into_iter().zip(has).zip(&mut all) {
                if has && cover.iter().any(|strength| *strength != 0) {
                    into.insert(block, cover.into_boxed_slice());
                }
            }
        }
        let [shore, body] = all;
        shaped.covers = Arc::new(vec![(line.shore.clone(), shore), (line.texture.clone(), body)]);
        shaped
    }
    fn blocks(&self) -> BTreeSet<[i32; 2]> {
        self.tracks.iter().flat_map(|track| track.near.keys().copied()).collect()
    }
    fn near(&self, place: [f64; 2]) -> Option<Near> {
        let (track, (plain, along)) = self.tracks.iter().enumerate().filter_map(|(k, track)| Some((k, track.at(place)?))).min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))?;
        // both sides ask the place on the first one: they get the same edge
        let at = if track == 0 { place } else { self.line.symmetry.place(At::of(place[0], place[1]), self.middle).real() };
        Some(Near { plain, far: plain + noise(at) * self.line.rough.real().max(0.0), track, along })
    }
    fn is_wet(&self, place: [f64; 2]) -> bool {
        self.near(place).is_some_and(|near| near.far < self.line.half())
    }
}

/// The ground below, as the map's file has it.
pub struct Ground<'a> {
    pub below: Below<'a>,
    pub sets: Sets<'a>,
    /// Which of the eight a texture is in a set.
    pub layer: &'a dyn Fn(usize, &str) -> Option<u8>,
    /// Which of the heights of the cliffs a corner stands on, None beyond the map.
    pub level: &'a dyn Fn(i32, i32) -> Option<u8>,
}
impl Cast {
    /// The hand's work alone.
    pub fn plain(project: &Project, level: &dyn Fn(i32, i32) -> Option<u8>) -> Self {
        let mut cast = Self { relief: project.relief().clone(), cliffs: Cliffs::default(), paint: project.paint().clone(), pools: Vec::new() };
        cast.stand_up(project.relief(), level);
        cast
    }
    /// How much higher a corner is than on the ground below, with the cliff it stands on.
    pub fn height(&self, x: i32, y: i32) -> i32 {
        self.relief.height(x, y) + self.cliffs.lift(x, y)
    }
    /// The cells whose corners or ways are not the same in the other one.
    pub fn differs(&self, other: &Self) -> BTreeSet<[i32; 4]> {
        self.relief.differs(&other.relief).into_iter().chain(self.cliffs.differs(&other.cliffs).into_iter().map(|[x, y, ..]| [x, y].map(|k| k.div_euclid(8) * 8)).map(|[x, y]| [x, y, x + 8, y + 8])).collect()
    }
    fn stand_up(&mut self, hand: &Relief, level: &dyn Fn(i32, i32) -> Option<u8>) {
        self.cliffs = Cliffs::of(&self.relief, level);
        for ([i, j], cell) in self.cliffs.cells() {
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| (i * WIDE + a, j * WIDE + b)) {
                if !cell.is_even() && self.relief.pass(x, y) == Pass::Own {
                    self.relief.set_pass(x, y, Pass::Shut);
                }
            }
        }
        // a slope is open between its walls, whatever an area shut there; the hand's own word counts
        for ([x, y], _, is_way) in self.cliffs.ramps().iter().flat_map(|ramp| ramp.cells()) {
            if hand.pass(x, y) == Pass::Own {
                self.relief.set_pass(x, y, if is_way { Pass::Own } else { Pass::Shut });
            }
        }
    }
}
/// Water of one look and one height in some blocks of the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    pub water: String,
    pub surface: Fixed,
    pub blocks: BTreeSet<[i32; 2]>,
}
/// The hand's work with the lines over it: what the engine's map is built with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cast {
    pub relief: Relief,
    /// What stands on another height of the game's cliffs; the relief's own heights lie on top of it.
    pub cliffs: Cliffs,
    pub paint: Paint,
    pub pools: Vec<Pool>,
}
struct Dyed {
    hand: Option<Coat>,
    by: Vec<(Covers, Vec<Option<u8>>)>,
    coat: Option<Coat>,
}
/// Keeps what does not change from one edit to the next.
#[derive(Default)]
pub struct Caster {
    shapes: HashMap<Id, Arc<Shaped>>,
    areas: BTreeMap<Id, Arc<Spread>>,
    dyed: HashMap<[i32; 2], Dyed>,
    /// The cliffs as they were cast last.
    cliffs: Cliffs,
}
/// A road through a river lies so deep under the water, in cells.
const FORD: f64 = 0.25;

impl Caster {
    pub fn cast(&mut self, project: &Project, ground: &Ground) -> Cast {
        let mut cast = Cast { relief: project.relief().clone(), cliffs: Cliffs::default(), paint: project.paint().clone(), pools: Vec::new() };
        self.shapes.retain(|id, _| project.line(*id).is_some());
        self.areas.retain(|id, _| project.area(*id).is_some());
        for (id, area) in project.areas() {
            if self.areas.get(&id).is_none_or(|has| has.laid.area != *area || has.laid.middle != project.middle) {
                match Spread::new(area, project.middle) {
                    Some(spread) => drop(self.areas.insert(id, Arc::new(spread))),
                    None => drop(self.areas.remove(&id)),
                }
            }
        }
        self.areas.values().for_each(|spread| spread_out(&mut cast, spread, ground));
        self.areas.values().for_each(|spread| ways_up(&mut cast.relief, spread, ground));
        cast.stand_up(project.relief(), ground.level);
        // the roads and the rivers lie on what stands there now
        self.cliffs = cast.cliffs.clone();
        let cliffs = cast.cliffs.clone();
        let below = |x: i32, y: i32| (ground.below)(x, y).map(|is| is + cliffs.lift(x, y));
        let ground = &Ground { below: &below, sets: ground.sets, layer: ground.layer, level: ground.level };
        let mut all: Vec<Arc<Shaped>> = Vec::new();
        for (id, line) in project.lines().filter(|(_, line)| line.points.len() > 1) {
            let shape = self.shapes.entry(id).or_insert_with(|| Arc::new(Shaped::new(line, project.middle)));
            if shape.line != *line || shape.middle != project.middle {
                *shape = Arc::new(Shaped::new(line, project.middle));
            }
            all.push(shape.clone());
        }
        // the roads go over the rivers
        all.sort_by_key(|shape| shape.line.course == Course::Road);
        let rivers = all.iter().take_while(|shape| shape.line.course == Course::River).cloned().collect::<Vec<_>>();
        for shape in &all {
            match shape.line.course {
                Course::River => river(&mut cast, shape, ground),
                Course::Road => road(&mut cast, shape, &rivers, project.relief(), ground),
            }
        }
        rivers.iter().for_each(|shape| pool(&mut cast, shape, ground));
        self.areas.values().for_each(|spread| spread_pools(&mut cast, spread, ground));
        let covers: Vec<Covers> = self.areas.values().map(|spread| spread.covers.clone()).chain(all.iter().map(|shape| shape.covers.clone())).collect();
        self.dye(&mut cast.paint, project.paint(), &covers, ground);
        cast
    }
    /// The hand's work with this line alone over it, for `Project::bake`.
    pub fn alone(project: &Project, ground: &Ground, id: Id) -> Cast {
        let mut one = project.clone();
        one.lines.retain(|line, _| *line == id);
        one.areas.retain(|area, _| *area == id);
        Self::default().cast(&one, ground)
    }
    /// A line or a slope covers something so wide at that place, as it was cast last.
    pub fn is_covered(&self, at: At, radius: f64) -> bool {
        self.cliffs.is_on_a_ramp(at.real(), radius) || self.shapes.values().any(|shape| shape.near(at.real()).is_some_and(|near| near.plain < shape.line.half() + radius))
    }
    /// Over the floor of a pit: where that has none (`is_bottomless`) nothing can stand.
    pub fn is_over_a_pit(&self, at: At) -> bool {
        let [x, y] = at.real().map(|k| k.floor() as i32);
        self.cliffs.is_pit(x, y)
    }
    /// The areas as they were cast last.
    pub(crate) fn areas(&self) -> impl Iterator<Item = (Id, &Laid)> {
        self.areas.iter().map(|(id, spread)| (*id, &spread.laid))
    }
    fn dye(&mut self, paint: &mut Paint, hand: &Paint, all: &[Covers], ground: &Ground) {
        let mut blocks: BTreeMap<[i32; 2], Vec<(Covers, Vec<Option<u8>>)>> = BTreeMap::new();
        for shape in all {
            for block in shape.iter().flat_map(|(_, cover)| cover.keys()).copied().collect::<BTreeSet<_>>() {
                let Some(set) = (ground.sets)(block) else { continue };
                let layer = |cover: &Cover, name: &str| cover.contains_key(&block).then(|| (ground.layer)(set, name)).flatten();
                let layers: Vec<Option<u8>> = shape.iter().map(|(name, cover)| layer(cover, name)).collect();
                if layers.iter().any(Option::is_some) {
                    blocks.entry(block).or_default().push((shape.clone(), layers));
                }
            }
        }
        self.dyed.retain(|block, _| blocks.contains_key(block));
        for (block, by) in blocks {
            let coat = hand.coat(block);
            let is_same = |dyed: &Dyed| {
                let same = match (&dyed.hand, coat) {
                    (Some(a), Some(b)) => a.is_same(b),
                    (a, b) => a.is_none() && b.is_none(),
                };
                same && dyed.by.len() == by.len() && dyed.by.iter().zip(&by).all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1)
            };
            if !self.dyed.get(&block).is_some_and(is_same) {
                let points = (0..(SIDE * SIDE) as usize).map(|k| {
                    let was = coat.map_or(0, |coat| coat.points()[k]);
                    let mut share: Option<[f32; 9]> = None;
                    for (shape, layers) in &by {
                        for ((_, cover), layer) in shape.iter().zip(layers) {
                            let (Some(layer), Some(cover)) = (layer, cover.get(&block)) else { continue };
                            if cover[k] == 0 {
                                continue;
                            }
                            let part = f32::from(cover[k]) / 255.0;
                            let mut is = share.unwrap_or_else(|| shares(was));
                            is.iter_mut().for_each(|share| *share *= 1.0 - part);
                            is[usize::from(*layer & 7)] += WHOLE as f32 * part;
                            share = Some(is);
                        }
                    }
                    share.map_or(was, whole)
                });
                let coat_now = Coat::of(points.collect());
                self.dyed.insert(block, Dyed { hand: coat.cloned(), by, coat: coat_now });
            }
            paint.put(block, self.dyed[&block].coat.as_ref());
        }
    }
}
fn shares(point: u32) -> [f32; 9] {
    let parts = parts(point);
    let left = WHOLE - parts.iter().sum::<i32>();
    std::array::from_fn(|k| parts.get(k).map_or(left, |part| *part) as f32)
}
/// The corners of the cells a shape may reach.
fn corners(shape: &Shaped) -> impl Iterator<Item = [i32; 2]> {
    shape.blocks().into_iter().flat_map(|[x, y]| (0..BLOCK * BLOCK).map(move |k| [x * BLOCK + k % BLOCK, y * BLOCK + k / BLOCK]))
}
fn part(height: f64) -> i32 {
    ((height * f64::from(PARTS)).round() as i32).clamp(LOWEST, HIGHEST)
}
fn river(cast: &mut Cast, shape: &Shaped, ground: &Ground) {
    let line = &shape.line;
    let (half, bank, surface, depth) = (line.half(), line.soft().max(0.5), line.surface.real(), line.depth.real().max(0.0));
    let slope = half.min(3.0);
    for [x, y] in corners(shape) {
        if let (Some(near), Some(below)) = (shape.near([x, y].map(f64::from)), (ground.below)(x, y)) {
            let is = f64::from(below + cast.relief.height(x, y)) / f64::from(PARTS);
            let to = if near.far <= half { surface - depth * smooth((half - near.far) / slope) } else { surface + (is - surface) * smooth((near.far - half) / bank) };
            if near.far < half + bank {
                cast.relief.set_height(x, y, part(to) - below);
            }
        }
        let is_cell = [[0, 0], [1, 0], [0, 1], [1, 1]].iter().all(|[i, j]| (ground.below)(x + i, y + j).is_some());
        if line.is_shut && is_cell && cast.relief.pass(x, y) == Pass::Own && shape.is_wet([x, y].map(|k| f64::from(k) + 0.5)) {
            cast.relief.set_pass(x, y, Pass::Shut);
        }
    }
}
fn road(cast: &mut Cast, shape: &Shaped, rivers: &[Arc<Shaped>], hand: &Relief, ground: &Ground) {
    let line = &shape.line;
    let (half, side) = (line.half(), line.soft() + 0.5);
    let ford = |place: [f64; 2]| rivers.iter().filter(|river| river.is_wet(place)).map(|river| river.line.surface.real() - FORD).reduce(f64::max);
    let height = |relief: &Relief, [x, y]: [f64; 2]| {
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (u, v) = (x - x.floor(), y - y.floor());
        let of = |i: i32, j: i32| Some(f64::from((ground.below)(i, j)? + relief.height(i, j)) / f64::from(PARTS));
        Some((of(i, j)? * (1.0 - u) + of(i + 1, j)? * u) * (1.0 - v) + (of(i, j + 1)? * (1.0 - u) + of(i + 1, j + 1)? * u) * v)
    };
    // how high it lies along its way, three cells on both sides taken together, twice
    let along = |track: &Track| {
        let mut all: Vec<Option<f64>> = track.way.iter().map(|place| height(&cast.relief, *place).map(|is| ford(*place).map_or(is, |ford| ford.max(is)))).collect();
        for _ in 0..2 {
            all = (0..all.len()).map(|k| {
                all[k]?;
                let reach = 6.min(k).min(all.len() - 1 - k);
                let near: Vec<f64> = all[k - reach..=k + reach].iter().flatten().copied().collect();
                Some(near.iter().sum::<f64>() / near.len() as f64)
            }).collect();
        }
        all
    };
    let heights: Vec<Vec<Option<f64>>> = shape.tracks.iter().map(along).collect();
    let mut made: Vec<([i32; 2], i32)> = Vec::new();
    for [x, y] in corners(shape) {
        let place = [x, y].map(f64::from);
        let (Some(near), Some(below)) = (shape.near(place), (ground.below)(x, y)) else { continue };
        let by = smooth((half + side - near.plain) / side);
        let ford = ford(place);
        if by > 0.0 && (line.is_level || ford.is_some()) {
            let is = f64::from(below + cast.relief.height(x, y)) / f64::from(PARTS);
            let (k, t) = (near.along.floor() as usize, near.along.fract());
            let of = |k: usize| heights[near.track].get(k).copied().flatten();
            let level = of(k).map(|a| a + (of(k + 1).unwrap_or(a) - a) * t).filter(|_| line.is_level);
            let to = level.unwrap_or(is).max(ford.unwrap_or(f64::MIN));
            made.push(([x, y], part(is + (to - is) * by) - below));
        }
        if near_cell(shape, x, y) < half && hand.pass(x, y) == Pass::Own {
            cast.relief.set_pass(x, y, Pass::Own);
        }
    }
    made.into_iter().for_each(|([x, y], height)| cast.relief.set_height(x, y, height));
}
fn near_cell(shape: &Shaped, x: i32, y: i32) -> f64 {
    shape.near([x, y].map(|k| f64::from(k) + 0.5)).map_or(f64::MAX, |near| near.plain)
}
fn pool(cast: &mut Cast, shape: &Shaped, ground: &Ground) {
    let line = &shape.line;
    let is_wet = |place: [f64; 2]| shape.near(place).is_some_and(|near| near.far < line.half() + line.soft());
    pour(cast, shape.blocks(), &line.water, line.surface, &is_wet, ground);
}
fn pour(cast: &mut Cast, all: BTreeSet<[i32; 2]>, water: &str, height: Fixed, reaches: &dyn Fn([f64; 2]) -> bool, ground: &Ground) {
    let surface = part(height.real());
    // a block has one water: the one that was there first
    let taken: BTreeSet<[i32; 2]> = cast.pools.iter().flat_map(|pool| pool.blocks.iter().copied()).collect();
    let is_wet = |[x, y]: [i32; 2]| reaches([x, y].map(f64::from)) && (ground.below)(x, y).is_some_and(|below| below + cast.relief.height(x, y) < surface);
    let has = |[left, bottom]: &[i32; 2]| (0..=BLOCK).any(|j| (0..=BLOCK).any(|i| is_wet([left * BLOCK + i, bottom * BLOCK + j])));
    let blocks: BTreeSet<[i32; 2]> = all.into_iter().filter(|block| (ground.sets)(*block).is_some() && !taken.contains(block) && has(block)).collect();
    if blocks.is_empty() {
        return;
    }
    match cast.pools.iter_mut().find(|pool| pool.water == water && pool.surface == height) {
        Some(pool) => pool.blocks.extend(blocks),
        None => cast.pools.push(Pool { water: water.to_owned(), surface: height, blocks }),
    }
}

/// An area with its paint.
struct Spread {
    laid: Laid,
    covers: Covers,
}
impl Spread {
    fn new(area: &Area, middle: At) -> Option<Self> {
        let laid = Laid::new(area, middle)?;
        let mut blocks = BTreeSet::new();
        for [left, bottom, right, top] in laid.sides() {
            for y in bottom.div_euclid(BLOCK)..=top.div_euclid(BLOCK) {
                (left.div_euclid(BLOCK)..=right.div_euclid(BLOCK)).for_each(|x| { blocks.insert([x, y]); });
            }
        }
        let covers = laid.textures().into_iter().map(|(name, strength)| {
            let mut all = Cover::new();
            for block in &blocks {
                let cover: Vec<u8> = (0..SIDE * SIDE).map(|k| {
                    let place = [block[0] * SIDE + k % SIDE, block[1] * SIDE + k / SIDE].map(|k| (f64::from(k) + 0.5) / f64::from(POINTS));
                    (strength(place) * 255.0).round() as u8
                }).collect();
                if cover.iter().any(|strength| *strength != 0) {
                    all.insert(*block, cover.into_boxed_slice());
                }
            }
            (name, all)
        }).collect();
        Some(Self { covers: Arc::new(covers), laid })
    }
    fn corners(&self) -> BTreeSet<[i32; 2]> {
        self.laid.sides().into_iter().flat_map(|[left, bottom, right, top]| (bottom..=top).flat_map(move |y| (left..=right).map(move |x| [x, y]))).collect()
    }
}
fn spread_out(cast: &mut Cast, spread: &Spread, ground: &Ground) {
    let (area, corners) = (&spread.laid.area, spread.corners());
    let height = |cast: &Cast, x: i32, y: i32| Some(f64::from((ground.below)(x, y)? + cast.relief.height(x, y)) / f64::from(PARTS));
    let level = area.land.is_level.then(|| {
        let all: Vec<f64> = corners.iter().filter(|[x, y]| spread.laid.depth([x, y].map(|k| f64::from(*k))) > 0.0).filter_map(|[x, y]| height(cast, *x, *y)).collect();
        all.iter().sum::<f64>() / all.len().max(1) as f64
    });
    for [x, y] in corners {
        let place = [x, y].map(f64::from);
        if let (Some((deep, up, wet)), Some(is), Some(below)) = (spread.laid.ground(place), height(cast, x, y), (ground.below)(x, y)) {
            let even = level.map_or(is, |level| is + (level - is) * smooth(deep / area.land.slope.real().max(0.5)));
            let to = even + up;
            let to = match area.water.as_ref().filter(|_| wet > 0.0) {
                // half of the way it goes down to the water's surface, the other half below it
                Some(water) => {
                    let (surface, depth) = (water.surface.real(), water.depth.real().max(0.0));
                    if wet < 0.5 { to + (surface.min(to) - to) * smooth(wet * 2.0) } else { surface.min(to) - depth * smooth(wet * 2.0 - 1.0) }
                }
                None => to,
            };
            if to != is {
                cast.relief.set_height(x, y, part(to) - below);
            }
        }
        if let Some(ledge) = Some([x, y]).filter(|at| at.iter().all(|k| k.rem_euclid(WIDE) == 0)).and_then(|_| spread.laid.ledge(place)) {
            cast.relief.set_ledge(x, y, ledge);
        }
        let is_cell = [[0, 0], [1, 0], [0, 1], [1, 1]].iter().all(|[i, j]| (ground.below)(x + i, y + j).is_some());
        if is_cell && cast.relief.pass(x, y) == Pass::Own && spread.laid.is_shut([x, y]) {
            cast.relief.set_pass(x, y, Pass::Shut);
        }
    }
}
/// The slopes up an area's sheer walls, evenly around it; on its other side the same.
fn ways_up(relief: &mut Relief, spread: &Spread, ground: &Ground) {
    let area = &spread.laid.area;
    for place in spread.laid.ways_up() {
        for ramp in relief.fit(ground.level, place, (area.land.wide.real().round() as i32).max(WIDE), area.land.walls == Walls::Made, area.symmetry, spread.laid.middle) {
            relief.add_ramp(ramp);
        }
    }
}
fn spread_pools(cast: &mut Cast, spread: &Spread, ground: &Ground) {
    let Some(water) = &spread.laid.area.water else { return };
    let blocks = spread.laid.sides().into_iter().flat_map(|[left, bottom, right, top]| {
        (bottom.div_euclid(BLOCK)..=top.div_euclid(BLOCK)).flat_map(move |y| (left.div_euclid(BLOCK)..=right.div_euclid(BLOCK)).map(move |x| [x, y]))
    }).collect();
    pour(cast, blocks, &water.look, water.surface, &|place| spread.laid.ground(place).is_some_and(|ground| ground.2 > 0.0), ground);
}

/// One line before and after an edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bend {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Line>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Line>,
}

impl Line {
    /// All of it elsewhere.
    pub fn moved(&self, by: At) -> Self {
        Self { points: self.points.iter().map(|at| at.plus(by)).collect(), ..self.clone() }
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
