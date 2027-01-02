//! A piece of the map told by its outline and its numbers: a forest, mountains, a swamp, a village. What stands in it, how its ground lies and what it
//! is painted with is made of them again and again, always the same from the same ones: it can be moved, bent and changed as long as the map lives,
//! and neither the hand's work nor the ground below is touched. A road through it, a building put by hand, a camp clear their own place.
//!
//! Every field is a layer that may be there or not: no sort of area is known here, only layers. What a forest is made of says who makes the area.
use crate::{
    cliffs::{even_out, Ledge, WIDE},
    joints::{self, Ends, Piece},
    grain::{Grain, GrainForm},
    lines::{bend, far, smooth},
    place::{Angle, At, Fixed, Symmetry},
    project::{Decor, Id, Thing},
    scatter::{Chance, Seed},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Flat,
    /// Ridges and what the water has washed out of them.
    Peaks,
    Hills,
    /// Walls with ways between them; every way leads to every other one.
    Caves,
    /// Waves of sand, all of them lie one way: gently up, steeply down.
    Dunes,
    /// Even steps from the outline to the middle.
    Steps,
    /// A ring with a hollow in it.
    Crater,
}
/// Where in the area a layer is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    #[default]
    All,
    Edge,
    Middle,
    /// Out of the area's own water, in it, at its shore.
    Dry,
    Wet,
    Shore,
    /// By the area's own ground.
    Flat,
    Steep,
}
/// The sheer walls of what stands out of the ground, or goes down into it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Walls {
    #[default]
    None,
    Rock,
    /// Laid of stones by hands.
    Made,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rise {
    pub form: Form,
    /// Cells up; below nothing: a hollow.
    pub height: Fixed,
    /// So many cells it takes from the outline to its whole height.
    pub slope: Fixed,
    /// Cells from one ridge, hill or wall to the next.
    pub size: Fixed,
    /// How much of it the water has worn away, 0 to 1.
    pub wear: Fixed,
    /// What was there before is made even first.
    pub is_level: bool,
    /// Up to the game's highest cliffs, or down to its lowest; `height` lies on top of that.
    pub walls: Walls,
    /// So many slopes go up its walls, each so many cells wide.
    pub ways: u8,
    pub wide: Fixed,
}
impl Default for Rise {
    fn default() -> Self {
        Self { form: Form::Flat, height: Fixed(0), slope: Fixed::of(4.0), size: Fixed::of(8.0), wear: Fixed::of(0.3), is_level: false, walls: Walls::None, ways: 0, wide: Fixed::of(4.0) }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tint {
    /// By its name in the game's data.
    pub texture: String,
    /// How much of the area it covers, 0 to 1, and how large its spots are, in cells.
    pub share: Fixed,
    pub size: Fixed,
    pub zone: Zone,
    /// Even: spots of the area's own.
    pub grain: GrainForm,
}
impl Default for Tint {
    fn default() -> Self {
        Self { texture: String::new(), share: Fixed::of(1.0), size: Fixed::of(5.0), zone: Zone::All, grain: GrainForm::Even }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wet {
    /// CWater.
    pub look: String,
    pub surface: Fixed,
    pub depth: Fixed,
    /// How much of the area lies under it, 0 to 1: 1 is a lake, a third is a swamp. `size`: of its pools, in cells.
    pub share: Fixed,
    pub size: Fixed,
}
impl Default for Wet {
    fn default() -> Self {
        Self { look: String::new(), surface: Fixed::of(7.5), depth: Fixed::of(1.0), share: Fixed::of(1.0), size: Fixed::of(9.0) }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub seeds: Vec<Seed>,
    /// Cells from one to the next, at the least.
    pub every: Fixed,
    /// The smallest and the largest, 1: as the game has it.
    pub sizes: [Fixed; 2],
    /// 0 to 1: how many of the places are taken; how much they keep together.
    pub share: Fixed,
    pub clumps: Fixed,
    pub zone: Zone,
    pub is_turned: bool,
    pub order: Order,
    /// Cells from one row, or ring, to the next; 0: as from one thing to the next.
    pub aisle: Fixed,
    /// Degrees each of an order is turned besides: a hedge around a middle lies along its ring.
    pub turn: Fixed,
    /// One of these stands in the same place: the fruit in the crown of a tree is a thing of its own in the game.
    pub with: Vec<Seed>,
}
impl Default for Growth {
    fn default() -> Self {
        Self { seeds: Vec::new(), every: Fixed::of(3.0), sizes: [Fixed::of(0.85), Fixed::of(1.2)], share: Fixed::of(0.8), clumps: Fixed::of(0.3), zone: Zone::All, is_turned: true, order: Order::Wild, aisle: Fixed(0), turn: Fixed(0), with: Vec::new() }
    }
}
/// How things stand to each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    #[default]
    Wild,
    /// One beside the other, all of them look the same way.
    Rows,
    /// Around the middle, and looking at it.
    Rings,
    /// One alone in the middle.
    Middle,
}
/// Walls on a net of squares.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Maze {
    /// One of them for each piece of a wall; so long is a piece, and so it has to be turned for its length to lie along the wall.
    pub seeds: Vec<Seed>,
    pub long: Fixed,
    pub turn: Fixed,
    /// So many pieces a square is wide.
    pub wide: u8,
    /// Rooms with doors, else ways with one way through.
    pub has_rooms: bool,
    /// 0 to 1: how much of the walls has fallen.
    pub fallen: Fixed,
}
impl Default for Maze {
    fn default() -> Self {
        Self { seeds: Vec::new(), long: Fixed::of(3.0), turn: Fixed(0), wide: 1, has_rooms: false, fallen: Fixed(0) }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    /// One street and lanes across it.
    #[default]
    Street,
    /// Around a square.
    Round,
    /// Streets along and across.
    Blocks,
}
/// A piece of a fence: whole, so that the area needs no catalogue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rail {
    pub name: String,
    pub variation: u16,
    #[serde(default)]
    pub ends: Option<Ends>,
    #[serde(default)]
    pub step: Option<Fixed>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Houses {
    pub plan: Plan,
    pub seeds: Vec<Seed>,
    /// Cells between two houses, and across a street.
    pub every: Fixed,
    pub width: Fixed,
    /// What the streets are painted with; empty: nothing.
    pub road: String,
    /// What stands on the square: one of them.
    pub middle: Vec<Seed>,
    /// Barrels, carts and the like beside the houses, so many to a house at the most.
    pub props: Vec<Seed>,
    pub many: u8,
    pub lamps: Vec<Seed>,
    pub fence: Option<Rail>,
}
impl Default for Houses {
    fn default() -> Self {
        Self { plan: Plan::Street, seeds: Vec::new(), every: Fixed::of(1.0), width: Fixed::of(4.0), road: String::new(), middle: Vec::new(), props: Vec::new(), many: 3, lamps: Vec::new(), fence: None }
    }
}
/// Animals that go about by themselves: units of the game's data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Herd {
    pub unit: String,
    pub many: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Area {
    /// What it was made as, for the panel alone: the sort and the family of things it is made of.
    pub look: String,
    pub family: String,
    /// The corners of its outline, three at least.
    pub points: Vec<At>,
    pub is_bent: bool,
    /// Another number is another forest in the same outline.
    pub seed: u32,
    /// Where its chance is counted from: it goes with the area and stays when a corner is moved.
    pub origin: At,
    /// So far, in cells, the edge goes in and out.
    pub rough: Fixed,
    pub land: Rise,
    /// One cannot walk through it, but for the roads.
    pub is_shut: bool,
    pub tints: Vec<Tint>,
    pub water: Option<Wet>,
    pub growth: Vec<Growth>,
    pub houses: Option<Houses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maze: Option<Maze>,
    pub herds: Vec<Herd>,
    /// The same on the map's other side.
    pub symmetry: Symmetry,
}

/// One area before and after an edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Remade {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Area>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Area>,
}

/// More of an area than that is not made: the engine stands still when it has too many decorations.
pub const MOST_GROWN: usize = 1500;
/// An area is no wider and no higher than that, in cells.
const WIDEST: i32 = 256;

impl Area {
    /// The outline, half a cell from one place to the next, its first place again at the end.
    pub fn outline(&self) -> Vec<[f64; 2]> {
        let mut points: Vec<[f64; 2]> = self.points.iter().map(|at| at.real()).collect();
        points.dedup();
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let many = points.len();
        if many < 3 {
            return Vec::new();
        }
        let mut way = vec![points[0]];
        for k in 0..many {
            let [a, b, c, d] = [k + many - 1, k, k + 1, k + 2].map(|k| points[k % many]);
            let steps = (far(b, c) * 2.0).ceil().max(1.0) as usize;
            for step in 1..=steps {
                let t = step as f64 / steps as f64;
                way.push(if self.is_bent { bend([a, b, c, d], t) } else { [b[0] + (c[0] - b[0]) * t, b[1] + (c[1] - b[1]) * t] });
            }
        }
        way
    }
    pub fn moved(&self, by: At) -> Self {
        Self { points: self.points.iter().map(|at| at.plus(by)).collect(), origin: self.origin.plus(by), ..self.clone() }
    }
    /// Turned and made larger about a place.
    pub fn turned(&self, by: Angle, size: f64, about: At) -> Self {
        let of = |at: &At| {
            let [x, y] = at.around(about, by).minus(about).real();
            about.plus(At::of(x * size, y * size))
        };
        Self { points: self.points.iter().map(of).collect(), origin: of(&self.origin), ..self.clone() }
    }
    /// How deep inside a place is, in cells; below nothing: outside.
    pub fn depth(&self, at: At) -> f64 {
        depth_in(&self.outline(), at.real())
    }
    /// A round one, so many cells from its middle to its edge.
    pub fn round(&self, middle: At, radius: f64) -> Self {
        let corner = |k: usize| {
            let (sin, cos) = (k as f64 / 8.0 * std::f64::consts::TAU).sin_cos();
            middle.plus(At::of(radius * cos, radius * sin))
        };
        Self { points: (0..8).map(corner).collect(), is_bent: true, origin: middle, ..self.clone() }
    }
    pub fn middle(&self) -> At {
        let many = self.points.len().max(1) as f64;
        let sum = self.points.iter().fold([0.0; 2], |sum, at| [sum[0] + at.real()[0], sum[1] + at.real()[1]]);
        At::of(sum[0] / many, sum[1] / many)
    }
    /// What others have there goes: a house stands in no wood, a lake has no bushes in it.
    pub(crate) fn clears(&self) -> bool {
        self.houses.is_some() || self.maze.is_some() || self.water.as_ref().is_some_and(|water| water.share.real() > 0.99)
    }
}

// ---- chance that belongs to a place

pub(crate) fn hash(x: i64, y: i64, salt: u64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
    h = (h ^ h >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ h >> 32).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ h >> 30
}
pub(crate) fn part(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}
/// 0 to 1, one cell of the noise from hill to hill.
pub(crate) fn noise([x, y]: [f64; 2], salt: u64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (smooth(x - i), smooth(y - j));
    let at = |a: i64, b: i64| part(hash(i as i64 + a, j as i64 + b, salt));
    (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v
}
/// Four noises one in the other.
pub(crate) fn cloud([x, y]: [f64; 2], salt: u64) -> f64 {
    let (mut sum, mut strength, mut whole) = (0.0, 1.0, 0.0);
    for k in 0..4 {
        let wide = f64::from(1 << k);
        sum += strength * noise([x * wide, y * wide], salt.wrapping_add(k as u64 * 101));
        whole += strength;
        strength *= 0.5;
    }
    sum / whole
}
/// Sharp ridges, 0 to 1.
fn ridges([x, y]: [f64; 2], salt: u64) -> f64 {
    let (mut sum, mut strength, mut whole, mut before) = (0.0, 1.0, 0.0, 1.0);
    for k in 0..4 {
        let wide = f64::from(1 << k);
        let ridge = 1.0 - (noise([x * wide, y * wide], salt.wrapping_add(k as u64 * 211)) * 2.0 - 1.0).abs();
        let ridge = ridge * ridge;
        sum += strength * ridge * before;
        whole += strength;
        (strength, before) = (strength * 0.5, ridge);
    }
    sum / whole
}

// ---- the area by itself

/// A net of whole cells' corners with a number at each.
pub(crate) struct Net {
    pub low: [i32; 2],
    pub wide: i32,
    pub high: i32,
    pub all: Vec<f64>,
}
impl Net {
    pub fn new(low: [i32; 2], wide: i32, high: i32) -> Self {
        Self { low, wide, high, all: vec![0.0; (wide * high) as usize] }
    }
    pub fn of(&self, how: impl Fn([f64; 2], usize) -> f64) -> Self {
        let all = (0..self.all.len()).map(|k| how(self.place(k), k)).collect();
        Self { low: self.low, wide: self.wide, high: self.high, all }
    }
    pub fn place(&self, k: usize) -> [f64; 2] {
        [f64::from(self.low[0] + k as i32 % self.wide), f64::from(self.low[1] + k as i32 / self.wide)]
    }
    /// Between the corners; outside: as at the side.
    pub fn at(&self, [x, y]: [f64; 2]) -> f64 {
        let (x, y) = ((x - f64::from(self.low[0])).clamp(0.0, f64::from(self.wide - 1)), (y - f64::from(self.low[1])).clamp(0.0, f64::from(self.high - 1)));
        let (i, j) = ((x as i32).min(self.wide - 2).max(0), (y as i32).min(self.high - 2).max(0));
        let (u, v) = (x - f64::from(i), y - f64::from(j));
        let of = |i: i32, j: i32| self.all[(j * self.wide + i) as usize];
        (of(i, j) * (1.0 - u) + of(i + 1, j) * u) * (1.0 - v) + (of(i, j + 1) * (1.0 - u) + of(i + 1, j + 1) * u) * v
    }
    pub fn has(&self, [x, y]: [f64; 2]) -> bool {
        x >= f64::from(self.low[0]) && y >= f64::from(self.low[1]) && x <= f64::from(self.low[0] + self.wide - 1) && y <= f64::from(self.low[1] + self.high - 1)
    }
}
/// So deep inside a place is; below nothing: outside.
pub(crate) fn depth_in(way: &[[f64; 2]], [x, y]: [f64; 2]) -> f64 {
    if way.is_empty() {
        return f64::MIN;
    }
    let (mut near, mut inside) = (f64::MAX, false);
    for pair in way.windows(2) {
        let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        near = near.min((x - ax - dx * along).powi(2) + (y - ay - dy * along).powi(2));
        if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * dx {
            inside = !inside;
        }
    }
    if inside { near.sqrt() } else { -near.sqrt() }
}

/// One of the things an area is made of, on its first side.
pub(crate) struct Grown {
    pub thing: Thing,
    /// So wide it wants its place free, in cells.
    pub wide: f64,
}
/// What an area is by itself, whatever lies under it: kept while it stays the same.
pub(crate) struct Laid {
    pub area: Area,
    pub middle: At,
    deep: Net,
    /// Cells up from what is there.
    rise: Net,
    /// 1: as deep as its water is, 0: dry.
    wet: Net,
    shut: Vec<bool>,
    /// Which corners of the cliffs' cells stand on the other height; the first of them halved, how many a row has.
    ledges: Vec<bool>,
    ledges_from: [i32; 2],
    ledges_wide: usize,
    streets: Vec<Vec<[f64; 2]>>,
    /// How far the nearest street is.
    aside: Option<Net>,
    square: Option<([f64; 2], f64)>,
    deepest: f64,
    pub grown: Vec<Grown>,
}
/// The strength of a noise above which lies that share of the area.
pub(crate) fn above(share: f64, values: impl Iterator<Item = f64>) -> f64 {
    let mut all: Vec<f64> = values.collect();
    if all.is_empty() || share >= 1.0 {
        return f64::MIN;
    }
    if share <= 0.0 {
        return f64::MAX;
    }
    let k = (((1.0 - share) * all.len() as f64) as usize).min(all.len() - 1);
    *all.select_nth_unstable_by(k, f64::total_cmp).1
}

impl Laid {
    /// None: it is no area yet, or one too wide.
    pub fn new(area: &Area, middle: At) -> Option<Self> {
        let way = area.outline();
        if way.is_empty() {
            return None;
        }
        let side = |axis: usize| {
            let of = way.iter().map(|at| at[axis]);
            (of.clone().fold(f64::MAX, f64::min).floor() as i32 - 3, of.fold(f64::MIN, f64::max).ceil() as i32 + 3)
        };
        let ((left, right), (bottom, top)) = (side(0), side(1));
        let (wide, high) = (right - left + 1, top - bottom + 1);
        if wide > WIDEST || high > WIDEST {
            return None;
        }
        let salt = u64::from(area.seed).wrapping_mul(0x2545_f491_4f6c_dd1d);
        let origin = area.origin.real();
        let own = move |[x, y]: [f64; 2]| [x - origin[0], y - origin[1]];
        let empty = Net::new([left, bottom], wide, high);
        let rough = area.rough.real().max(0.0);
        let deep = empty.of(|at, _| {
            let deep = depth_in(&way, at);
            let [x, y] = own(at);
            deep + (noise([x / 2.5, y / 2.5], salt ^ 1) * 2.0 - 1.0) * rough.min(deep.max(0.0) + rough)
        });
        let deepest = deep.all.iter().copied().fold(0.0, f64::max);
        let slope = area.land.slope.real().max(0.25);
        let size = area.land.size.real().max(2.0);
        let height = area.land.height.real();
        let mut caves = Vec::new();
        let rise = match area.land.form {
            Form::Flat => empty.of(|_, k| height * smooth(deep.all[k] / slope)),
            Form::Hills => empty.of(|at, k| {
                let [x, y] = own(at);
                height * smooth(deep.all[k] / slope) * (0.25 + 0.75 * smooth((cloud([x / size, y / size], salt ^ 2) - 0.25) / 0.5))
            }),
            Form::Peaks => {
                let mut net = empty.of(|at, k| {
                    let [x, y] = own(at);
                    // it goes on rising to its middle
                    let dome = smooth(deep.all[k] / slope) * (0.45 + 0.55 * (deep.all[k] / deepest.max(1.0)).clamp(0.0, 1.0));
                    height * dome * (0.35 + 0.65 * ridges([x / size, y / size], salt ^ 3))
                });
                wear(&mut net, &deep, area.land.wear.real().clamp(0.0, 1.0), salt);
                net
            }
            Form::Dunes => {
                let (sin, cos) = (noise([f64::from(area.seed % 991) + 0.5, 0.5], 78) * std::f64::consts::TAU).sin_cos();
                empty.of(|at, k| {
                    let [x, y] = own(at);
                    let (along, across) = (x * cos + y * sin, y * cos - x * sin);
                    let t = (along / size + (cloud([x / size / 2.5, y / size / 2.5], salt ^ 2) - 0.5) * 3.0 + noise([across / size / 1.7, 0.5], salt ^ 9) * 0.5).rem_euclid(1.0);
                    let wave = if t < 0.7 { smooth(t / 0.7) } else { smooth((1.0 - t) / 0.3) };
                    height * smooth(deep.all[k] / slope) * (0.12 + wave * (0.45 + 0.55 * noise([x / size, y / size], salt ^ 3)))
                })
            }
            Form::Steps => {
                let many = (deepest / size).ceil().max(1.0);
                empty.of(|_, k| {
                    let deep = (deep.all[k] / size).clamp(0.0, many);
                    height * (deep.floor() + smooth(deep.fract() * size / slope)).min(many) / many
                })
            }
            Form::Crater => empty.of(|at, k| {
                let [x, y] = own(at);
                let deep = deep.all[k] + (noise([x / size, y / size], salt ^ 2) - 0.5) * slope * 0.6 * smooth(deep.all[k] / slope);
                if deep < slope { height * smooth(deep / slope) } else { height * (1.0 - 1.7 * smooth((deep - slope) / slope)) }
            }),
            Form::Caves => {
                caves = walls(&deep, own, size, slope, salt);
                // a corner is as high as the most of the cells around it
                empty.of(|_, k| {
                    let (i, j) = (k as i32 % wide, k as i32 / wide);
                    let around = [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().filter(|(a, b)| i + a >= 0 && j + b >= 0 && caves[((j + b) * wide + i + a) as usize]).count();
                    height * smooth(around as f64 / 3.0)
                })
            }
        };
        let wet = match &area.water {
            None => empty.of(|_, _| 0.0),
            Some(water) => {
                let (share, size) = (water.share.real(), water.size.real().max(2.0));
                let of = |at| {
                    let [x, y] = own(at);
                    cloud([x / size, y / size], salt ^ 4)
                };
                let line = above(share, (0..deep.all.len()).filter(|k| deep.all[*k] > 0.0).map(|k| of(deep.place(k))));
                empty.of(|at, k| {
                    let shore = smooth(deep.all[k] / slope);
                    if share > 0.99 { shore } else { shore * smooth((of(at) - line) / 0.12 + 0.2) }
                })
            }
        };
        let cell = |k: usize| {
            let [x, y] = deep.place(k);
            [x + 0.5, y + 0.5]
        };
        let shut = (0..deep.all.len()).map(|k| match area.land.form {
            Form::Caves => caves.get(k).copied().unwrap_or(false),
            Form::Peaks | Form::Hills | Form::Dunes | Form::Steps | Form::Crater => area.is_shut && deep.at(cell(k)) > 0.0 && rise.at(cell(k)).abs() > (height.abs() * 0.12).min(0.75),
            Form::Flat if area.water.is_some() => area.is_shut && wet.at(cell(k)) > 0.35,
            Form::Flat => area.is_shut && deep.at(cell(k)) > 0.5,
        }).collect();
        let ledges_from = [left, bottom].map(|k| k.div_euclid(WIDE));
        let ledges_wide = (wide / WIDE + 2) as usize;
        let mut ledges = Vec::new();
        if area.land.walls != Walls::None {
            ledges = (0..ledges_wide * (high / WIDE + 2) as usize).map(|k| {
                let place = [ledges_from[0] + (k % ledges_wide) as i32, ledges_from[1] + (k / ledges_wide) as i32].map(|k| f64::from(k * WIDE));
                let deep = if deep.has(place) { deep.at(place) } else { return false };
                deep > 1.0 && match area.land.form {
                    Form::Flat => deep > 1.5,
                    Form::Hills | Form::Peaks | Form::Dunes | Form::Steps | Form::Crater => rise.at(place).abs() > height.abs() * 0.3,
                    Form::Caves => {
                        let [i, j] = [place[0] as i32 - left, place[1] as i32 - bottom];
                        [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().filter(|(a, b)| i + a >= 0 && j + b >= 0 && caves[((j + b) * wide + i + a) as usize]).count() >= 3
                    }
                }
            }).collect();
            even_out(&mut ledges, ledges_wide);
        }
        let mut laid = Self { area: area.clone(), middle, deep, rise, wet, shut, ledges, ledges_from, ledges_wide, streets: Vec::new(), aside: None, square: None, deepest, grown: Vec::new() };
        laid.build(salt);
        laid.wall(salt);
        laid.grow(salt);
        laid.feed(salt);
        Some(laid)
    }
    /// The place on the area's own side, and how deep it lies there.
    fn own(&self, place: [f64; 2]) -> Option<([f64; 2], f64)> {
        let of = |at: [f64; 2]| self.deep.has(at).then(|| (at, self.deep.at(at)));
        let first = of(place);
        if self.area.symmetry == Symmetry::None {
            return first;
        }
        let other = of(self.area.symmetry.place(At::of(place[0], place[1]), self.middle).real());
        match (first, other) {
            (Some(a), Some(b)) => Some(if b.1 > a.1 { b } else { a }),
            (a, b) => a.or(b),
        }
    }
    pub fn depth(&self, place: [f64; 2]) -> f64 {
        self.own(place).map_or(f64::MIN, |own| own.1)
    }
    /// How deep it is inside, how far up it goes, how wet it is.
    pub fn ground(&self, place: [f64; 2]) -> Option<(f64, f64, f64)> {
        let (own, deep) = self.own(place)?;
        (deep > 0.0).then(|| (deep, self.rise.at(own), self.wet.at(own)))
    }
    fn stands(&self, [i, j]: [i32; 2]) -> bool {
        let [i, j] = [i - self.ledges_from[0], j - self.ledges_from[1]];
        i >= 0 && j >= 0 && (i as usize) < self.ledges_wide && self.ledges.get(j as usize * self.ledges_wide + i as usize) == Some(&true)
    }
    /// What it makes of a corner of the cliffs' cells.
    pub fn ledge(&self, place: [f64; 2]) -> Option<Ledge> {
        let (own, _) = self.own(place).filter(|_| !self.ledges.is_empty())?;
        self.stands(own.map(|k| (k / f64::from(WIDE)).round() as i32)).then(|| Ledge::new(if self.area.land.height < Fixed(0) { 0 } else { 3 }, self.area.land.walls == Walls::Made))
    }
    /// Where its slopes should be, on its own side: evenly around its middle, the first where its seed has it.
    pub fn ways_up(&self) -> Vec<[f64; 2]> {
        let (land, way) = (&self.area.land, self.area.outline());
        if self.ledges.is_empty() || land.height < Fixed(0) || land.ways == 0 || way.is_empty() {
            return Vec::new();
        }
        let middle = [0, 1].map(|k| way.iter().map(|at| at[k]).sum::<f64>() / way.len() as f64);
        let first = noise([f64::from(self.area.seed % 997) + 0.5, 0.5], 77);
        (0..land.ways.min(8)).filter_map(|k| {
            let (y, x) = ((first + f64::from(k) / f64::from(land.ways.min(8))) * std::f64::consts::TAU).sin_cos();
            // the last of its high ground on the way out
            let reach = f64::from(self.deep.wide + self.deep.high);
            (0..reach as i32 * 2).map(|far| [middle[0] + x * f64::from(far) / 2.0, middle[1] + y * f64::from(far) / 2.0]).filter(|at| self.stands(at.map(|k| (k / f64::from(WIDE)).round() as i32))).last()
        }).collect()
    }
    /// On its own side: a wall stands there.
    fn on_a_wall(&self, own: [f64; 2]) -> bool {
        let [i, j] = own.map(|k| (k / f64::from(WIDE)).floor() as i32);
        let round = [[i, j], [i + 1, j], [i, j + 1], [i + 1, j + 1]].map(|at| self.stands(at));
        !self.ledges.is_empty() && round.contains(&true) && round.contains(&false)
    }
    pub fn is_shut(&self, cell: [i32; 2]) -> bool {
        let Some((own, _)) = self.own(cell.map(|k| f64::from(k) + 0.5)) else { return false };
        let [i, j] = [0, 1].map(|k| own[k].floor() as i32 - self.deep.low[k]);
        (0..self.deep.wide).contains(&i) && (0..self.deep.high).contains(&j) && self.shut[(j * self.deep.wide + i) as usize]
    }
    /// The corners of the cells it may reach, on both sides.
    pub fn sides(&self) -> Vec<[i32; 4]> {
        let [left, bottom] = self.deep.low;
        let one = [left, bottom, left + self.deep.wide - 1, bottom + self.deep.high - 1];
        let mut all = vec![one];
        if self.area.symmetry != Symmetry::None {
            let [a, b] = [[one[0], one[1]], [one[2], one[3]]].map(|[x, y]| self.area.symmetry.place(At::of(f64::from(x), f64::from(y)), self.middle).real());
            all.push([a[0].min(b[0]).floor() as i32, a[1].min(b[1]).floor() as i32, a[0].max(b[0]).ceil() as i32, a[1].max(b[1]).ceil() as i32]);
        }
        all
    }
    fn zone(&self, zone: Zone, own: [f64; 2], deep: f64) -> f64 {
        let wet = || self.wet.at(own);
        let steep = || {
            let up = |x: f64, y: f64| self.rise.at([own[0] + x, own[1] + y]);
            if self.on_a_wall(own) { return 2.0; }
            (up(0.75, 0.0) - up(-0.75, 0.0)).hypot(up(0.0, 0.75) - up(0.0, -0.75)) / 1.5
        };
        let edge = (self.deepest * 0.4).clamp(1.5, 5.0);
        match zone {
            Zone::All => 1.0,
            Zone::Edge => smooth((edge - deep) / 1.0 + 0.5),
            Zone::Middle => smooth((deep - edge) / 1.0 + 0.5),
            Zone::Dry => smooth((0.25 - wet()) / 0.15),
            Zone::Wet => smooth((wet() - 0.45) / 0.2),
            Zone::Shore => (1.0 - ((wet() - 0.3).abs() / 0.28)).clamp(0.0, 1.0),
            Zone::Flat => smooth((0.55 - steep()) / 0.2),
            Zone::Steep => smooth((steep() - 0.45) / 0.2),
        }
    }
    /// How strong each texture is at the places asked for, one after another over the ground.
    pub fn textures(&self) -> Vec<(String, Box<dyn Fn([f64; 2]) -> f64 + '_>)> {
        let salt = u64::from(self.area.seed).wrapping_mul(0x2545_f491_4f6c_dd1d);
        let origin = self.area.origin.real();
        let mut all: Vec<(String, Box<dyn Fn([f64; 2]) -> f64 + '_>)> = Vec::new();
        for (k, tint) in self.area.tints.iter().enumerate().filter(|(_, tint)| !tint.texture.is_empty()) {
            let (share, size, salt) = (tint.share.real(), tint.size.real().max(1.0), salt ^ (20 + k as u64));
            let of = move |[x, y]: [f64; 2]| cloud([(x - origin[0]) / size, (y - origin[1]) / size], salt);
            let line = above(share, (0..self.deep.all.len()).filter(|k| self.deep.all[*k] > 0.0).map(|k| of(self.deep.place(k))));
            let zone = tint.zone;
            let grain = (tint.grain != GrainForm::Even).then(|| Grain { form: tint.grain, size: tint.size, share: tint.share });
            all.push((tint.texture.clone(), Box::new(move |place| {
                let Some((own, deep)) = self.own(place).filter(|own| own.1 > -0.5) else { return 0.0 };
                let edge = smooth((deep + (noise([own[0] * 1.7, own[1] * 1.7], salt ^ 7) - 0.5) * 0.9) / 0.9);
                let spot = if let Some(grain) = grain { grain.strength([own[0] - origin[0], own[1] - origin[1]], 1.0, salt) } else if share >= 1.0 { 1.0 } else { smooth((of(own) - line) / 0.08 + 0.5) };
                edge * spot * self.zone(zone, own, deep)
            })));
        }
        if let Some(houses) = self.area.houses.as_ref().filter(|houses| !houses.road.is_empty()) {
            let half = houses.width.real() / 2.0;
            all.push((houses.road.clone(), Box::new(move |place| {
                let Some((own, _)) = self.own(place) else { return 0.0 };
                let rough = (noise([own[0] * 1.3, own[1] * 1.3], salt ^ 9) - 0.5) * 0.7;
                let street = smooth((half - self.to_a_street(own) + rough) / 0.6 + 0.5);
                let square = self.square.map_or(0.0, |(at, radius)| smooth((radius - far(at, own) + rough) / 0.6 + 0.5));
                street.max(square)
            })));
        }
        all
    }
    fn to_a_street(&self, at: [f64; 2]) -> f64 {
        self.aside.as_ref().map_or(f64::MAX, |aside| aside.at(at))
    }

    // ---- houses

    fn build(&mut self, salt: u64) {
        let Some(houses) = self.area.houses.clone() else { return };
        let widest = houses.seeds.iter().map(|seed| seed.radius).fold(1.5, f64::max);
        let half = houses.width.real().max(1.0) / 2.0;
        // the place furthest from the outline, and which way the area is long
        let Some(top) = (0..self.deep.all.len()).max_by(|a, b| self.deep.all[*a].total_cmp(&self.deep.all[*b])) else { return };
        let middle = self.deep.place(top);
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for k in (0..self.deep.all.len()).filter(|k| self.deep.all[*k] > 0.0) {
            let [x, y] = self.deep.place(k);
            let (x, y) = (x - middle[0], y - middle[1]);
            (xx, xy, yy) = (xx + x * x, xy + x * y, yy + y * y);
        }
        let mut chance = Chance(salt ^ 0x5eed);
        let turn = 0.5 * (2.0 * xy).atan2(xx - yy) + (chance.next() - 0.5) * 0.35;
        let along = [turn.cos(), turn.sin()];
        let across = [-along[1], along[0]];
        let from = |at: [f64; 2], way: [f64; 2], far: f64| [at[0] + way[0] * far, at[1] + way[1] * far];
        let square = if houses.middle.is_empty() && houses.plan != Plan::Round { 0.0 } else { houses.middle.iter().map(|seed| seed.radius).fold(1.5, f64::max) + 2.0 };
        // a way from a place to where the area ends, bent a little; `open`: it goes out
        let deep = &self.deep;
        let street = |start: [f64; 2], way: [f64; 2], open: bool, salt: u64| {
            let mut all = vec![start];
            let side = [-way[1], way[0]];
            for step in 1..WIDEST {
                let far = f64::from(step);
                let off = (noise([far / 9.0, 0.5], salt) - 0.5) * (far / 6.0).min(1.0) * 3.0;
                let at = from(from(start, way, far), side, off);
                if !deep.has(at) || deep.at(at) < if open { -1.5 } else { widest * 0.6 } {
                    break;
                }
                all.push(at);
            }
            all
        };
        let both = |start: [f64; 2], way: [f64; 2], open: bool, salt: u64| {
            let mut all = street(start, [-way[0], -way[1]], open, salt);
            all.reverse();
            all.extend(street(start, way, open, salt ^ 1).into_iter().skip(1));
            all
        };
        let block = 4.0 * widest + 2.0 * half + 1.0;
        let offsets = |step: f64| (1..=((f64::from(WIDEST) / step) as i32)).flat_map(move |k| [f64::from(k) * step, -f64::from(k) * step]).take(24);
        let inside = |at: [f64; 2]| deep.has(at) && deep.at(at) > widest * 1.2;
        match houses.plan {
            Plan::Street => {
                self.streets.push(both(middle, along, true, salt ^ 31));
                for (k, off) in offsets(block * 1.35).enumerate() {
                    let start = from(middle, along, off);
                    if inside(start) {
                        self.streets.push(both(start, across, false, salt ^ (40 + k as u64)));
                    }
                }
            }
            Plan::Blocks => {
                self.streets.push(both(middle, along, true, salt ^ 31));
                self.streets.push(both(middle, across, true, salt ^ 32));
                for (k, off) in offsets(block).enumerate() {
                    for (start, way) in [(from(middle, across, off), along), (from(middle, along, off), across)] {
                        if inside(start) {
                            self.streets.push(both(start, way, false, salt ^ (40 + k as u64)));
                        }
                    }
                }
            }
            Plan::Round => {
                for k in 0..3 {
                    let turn = turn + f64::from(k) * std::f64::consts::TAU / 3.0 + (chance.next() - 0.5) * 0.6;
                    self.streets.push(street(middle, [turn.cos(), turn.sin()], true, salt ^ (31 + k as u64)));
                }
                let mut ring = square + 2.0 * widest + 1.0 + half;
                while ring + widest < self.deepest {
                    let corner = |k: usize| {
                        let (sin, cos) = (k as f64 / 48.0 * std::f64::consts::TAU).sin_cos();
                        [middle[0] + ring * cos, middle[1] + ring * sin]
                    };
                    self.streets.push((0..=48).map(corner).collect());
                    ring += block;
                }
            }
        }
        self.streets.retain(|way| way.len() > 2);
        self.aside = Some(self.deep.of(|at, _| self.streets.iter().map(|way| from_a_way(way, at).0).fold(f64::from(WIDEST), f64::min)));
        let deep = &self.deep;
        self.square = (square > 0.0).then_some((middle, square));

        let mut taken: Vec<([f64; 2], f64)> = Vec::new();
        let put = |grown: &mut Vec<Grown>, taken: &mut Vec<([f64; 2], f64)>, seed: &Seed, at: [f64; 2], facing: f64, size: f64| {
            taken.push((at, seed.radius * size));
            grown.push(Grown { thing: decor(seed, at, facing, size), wide: seed.radius * size * 0.8 });
        };
        let pick = |seeds: &[Seed], luck: f64| seeds.get((luck * seeds.len() as f64) as usize).or(seeds.last()).cloned();
        let mut grown = Vec::new();
        if let Some(seed) = pick(&houses.middle, chance.next()) {
            put(&mut grown, &mut taken, &seed, middle, turn.to_degrees() + 270.0, 1.0);
        }
        // the houses look at the street, or at the square where there are no streets around it
        let mut rows = self.streets.clone();
        if houses.plan == Plan::Round {
            let corner = |k: usize| {
                let (sin, cos) = (k as f64 / 48.0 * std::f64::consts::TAU).sin_cos();
                [middle[0] + (square - half) * cos, middle[1] + (square - half) * sin]
            };
            rows.insert(0, (0..=48).map(corner).collect());
        }
        for way in &rows {
            for side in [1.0, -1.0] {
                let mut next = 0.0;
                let mut passed = 0.0;
                let mut seed = pick(&houses.seeds, chance.next());
                for pair in way.windows(2) {
                    let long = far(pair[0], pair[1]).max(1e-6);
                    let ahead = [(pair[1][0] - pair[0][0]) / long, (pair[1][1] - pair[0][1]) / long];
                    for step in 0..((long * 2.0).ceil() as usize) {
                        let here = passed + step as f64 * 0.5;
                        let Some(house) = seed.clone().filter(|_| here >= next) else { continue };
                        let on = from(pair[0], ahead, step as f64 * 0.5);
                        let aside = [-ahead[1] * side, ahead[0] * side];
                        let at = from(on, aside, half + 0.4 + house.radius);
                        let fits = deep.has(at) && deep.at(at) > house.radius * 0.8
                            && self.square.is_none_or(|(middle, radius)| far(middle, at) > radius + house.radius * 0.8)
                            && self.to_a_street(at) > half + house.radius * 0.85
                            && taken.iter().all(|(other, radius)| far(*other, at) > radius + house.radius + houses.every.real() * 0.5);
                        if fits {
                            put(&mut grown, &mut taken, &house, at, (-aside[1]).atan2(-aside[0]).to_degrees(), 1.0);
                            next = here + house.radius * 2.0 + houses.every.real();
                            seed = pick(&houses.seeds, chance.next());
                        }
                    }
                    passed += long;
                }
            }
        }
        let yards: Vec<([f64; 2], f64)> = taken.iter().skip(usize::from(!houses.middle.is_empty())).copied().collect();
        for (at, radius) in yards {
            for _ in 0..(chance.next() * (f64::from(houses.many) + 1.0)) as usize {
                let (luck, turn, off, look) = (chance.next(), chance.next() * std::f64::consts::TAU, chance.next(), chance.next());
                let Some(prop) = pick(&houses.props, luck) else { break };
                let place = [at[0] + (radius + prop.radius + off * 0.8) * turn.cos(), at[1] + (radius + prop.radius + off * 0.8) * turn.sin()];
                let fits = deep.has(place) && deep.at(place) > prop.radius + 0.5 && self.to_a_street(place) > half + prop.radius
                    && self.square.is_none_or(|(middle, radius)| far(middle, place) > radius) && taken.iter().all(|(other, radius)| far(*other, place) > radius * 0.85 + prop.radius);
                if fits {
                    put(&mut grown, &mut taken, &prop, place, look * 360.0, 1.0);
                }
            }
        }
        for way in &self.streets {
            for (k, pair) in way.windows(2).enumerate().skip(4).step_by(9) {
                let Some(lamp) = pick(&houses.lamps, chance.next()) else { break };
                let ahead = (pair[1][1] - pair[0][1]).atan2(pair[1][0] - pair[0][0]);
                let side = if k / 9 % 2 == 0 { 1.0 } else { -1.0 };
                let at = from(pair[0], [-ahead.sin() * side, ahead.cos() * side], half + 0.3);
                if deep.at(at) > 0.8 && self.to_a_street(at) > half && taken.iter().all(|(other, radius)| far(*other, at) > radius * 0.7) {
                    put(&mut grown, &mut taken, &Seed { radius: 0.3, ..lamp }, at, (ahead + if side > 0.0 { -1.0 } else { 1.0 } * std::f64::consts::FRAC_PI_2).to_degrees(), 1.0);
                }
            }
        }
        if let Some(rail) = &houses.fence {
            self.fence(rail, half, &mut grown);
        }
        self.grown.extend(grown);
    }
    /// Along the outline, open where a street goes out.
    fn fence(&self, rail: &Rail, half: f64, grown: &mut Vec<Grown>) {
        let way = self.area.outline();
        let piece = Piece { set: &rail.name, ends: rail.ends, step: rail.step.map(Fixed::real) };
        let long = joints::line(piece, At::default(), At::of(40.0, 0.0), 1.0, false).len().max(1);
        let step = (((40.0 / long as f64) * 2.0).round() as usize).max(2);
        let corners: Vec<[f64; 2]> = way.iter().copied().step_by(step).collect();
        for k in 0..corners.len() {
            let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
            for pose in joints::line(piece, At::of(a[0], a[1]), At::of(b[0], b[1]), 1.0, false) {
                let at = pose.at.real();
                if self.to_a_street(at) > half + 1.2 {
                    let decor = Decor { name: rail.name.clone(), variation: rail.variation, scale: Fixed::of(pose.scale), height: Fixed(0), solid: None };
                    // a joint of its own says how the piece lies; without one the models of the game are long across the way they look
                    let facing = if rail.ends.is_some() { pose.facing } else { pose.facing.turned(Angle::of(90.0)) };
                    grown.push(Grown { thing: Thing::decor(decor, pose.at, facing), wide: 0.3 });
                }
            }
        }
    }

    /// The place furthest from the outline, and which way the area is long.
    fn frame(&self) -> Option<([f64; 2], f64)> {
        let top = (0..self.deep.all.len()).max_by(|a, b| self.deep.all[*a].total_cmp(&self.deep.all[*b]))?;
        // of a round one the net's first such corner is not its middle
        let own = self.area.middle().real();
        let middle = if self.deep.has(own) && self.deep.at(own) > self.deepest * 0.7 { own } else { self.deep.place(top) };
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for k in (0..self.deep.all.len()).filter(|k| self.deep.all[*k] > 0.0) {
            let [x, y] = self.deep.place(k);
            let (x, y) = (x - middle[0], y - middle[1]);
            (xx, xy, yy) = (xx + x * x, xy + x * y, yy + y * y);
        }
        // a round one is long no way at all: it lies straight on the map
        let is_long = (xx - yy).hypot(2.0 * xy) > (xx + yy) * 0.12;
        Some((middle, if is_long { 0.5 * (2.0 * xy).atan2(xx - yy) } else { 0.0 }))
    }
    /// A maze, or what is left of a house: every square is reached.
    fn wall(&mut self, salt: u64) {
        let Some(maze) = self.area.maze.clone().filter(|maze| !maze.seeds.is_empty()) else { return };
        let Some((middle, turn)) = self.frame() else { return };
        let long = maze.long.real().max(0.5);
        let side = long * f64::from(maze.wide.max(1));
        let (sin, cos) = turn.sin_cos();
        // squares are counted from the middle one
        let place = |i: f64, j: f64| [middle[0] + (i * cos - j * sin) * side, middle[1] + (i * sin + j * cos) * side];
        let reach = ((f64::from(self.deep.wide.max(self.deep.high)) / side) as i32 / 2 + 1).min(60);
        let is_in = |[i, j]: [i32; 2]| [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].iter().all(|(a, b)| {
            let at = place(f64::from(i) + a, f64::from(j) + b);
            self.deep.has(at) && self.deep.at(at) > 0.2
        });
        let cells: Vec<[i32; 2]> = (-reach..=reach).flat_map(|j| (-reach..=reach).map(move |i| [i, j])).filter(|cell| is_in(*cell)).collect();
        let index: std::collections::HashMap<[i32; 2], usize> = cells.iter().enumerate().map(|(k, cell)| (*cell, k)).collect();
        let mut chance = Chance(salt ^ 0x3a2e);
        // each square's room; in a maze every one is a room of its own
        let mut room: Vec<usize> = (0..cells.len()).collect();
        if maze.has_rooms {
            let mut has = vec![false; cells.len()];
            for k in 0..cells.len() {
                let (wide, high) = (1 + (chance.next() * 2.6) as i32, 1 + (chance.next() * 2.6) as i32);
                if has[k] {
                    continue;
                }
                for (i, j) in (0..high).flat_map(|j| (0..wide).map(move |i| (i, j))) {
                    if let Some(other) = index.get(&[cells[k][0] + i, cells[k][1] + j]).filter(|other| !has[**other]) {
                        (has[*other], room[*other]) = (true, k);
                    }
                }
            }
        }
        // the walls between two squares, in the order of chance: the first that joins two parts is a way through
        let mut between: Vec<(f64, usize, usize)> = Vec::new();
        for (k, [i, j]) in cells.iter().enumerate() {
            for next in [[i + 1, *j], [*i, j + 1]] {
                if let Some(other) = index.get(&next).filter(|other| room[**other] != room[k]) {
                    between.push((chance.next(), k, *other));
                }
            }
        }
        between.sort_by(|a, b| a.0.total_cmp(&b.0));
        fn root(all: &mut [usize], mut k: usize) -> usize {
            while all[k] != k {
                all[k] = all[all[k]];
                k = all[k];
            }
            k
        }
        let mut parts = room.clone();
        let mut open = std::collections::HashSet::new();
        for (luck, a, b) in &between {
            let (x, y) = (root(&mut parts, *a), root(&mut parts, *b));
            // a few more, so that there is not one way alone
            if x != y || *luck > 0.93 {
                parts[x] = y;
                open.insert((*a, *b));
            }
        }
        // two ways out, one from the other as far as they can be
        let outer: Vec<([i32; 2], [i32; 2])> = cells.iter().flat_map(|cell| [[1, 0], [-1, 0], [0, 1], [0, -1]].map(|way| (*cell, way))).filter(|(cell, way)| !index.contains_key(&[cell[0] + way[0], cell[1] + way[1]])).collect();
        let first = outer.get((chance.next() * outer.len() as f64) as usize).copied();
        let last = first.and_then(|(from, _)| outer.iter().copied().max_by_key(|(cell, _)| (cell[0] - from[0]).pow(2) + (cell[1] - from[1]).pow(2)));
        let mut lines: Vec<([i32; 2], [i32; 2])> = outer.into_iter().filter(|one| Some(*one) != first && Some(*one) != last).collect();
        lines.extend(between.iter().filter(|(_, a, b)| !open.contains(&(*a, *b))).map(|(_, a, b)| (cells[*a], [cells[*b][0] - cells[*a][0], cells[*b][1] - cells[*a][1]])));
        let mut grown = Vec::new();
        for (cell, [a, b]) in lines {
            for n in 0..maze.wide.max(1) {
                let (falls, which) = (chance.next(), chance.next());
                if falls < maze.fallen.real() || self.grown.len() + grown.len() >= MOST_GROWN {
                    continue;
                }
                let along = (f64::from(n) + 0.5) / f64::from(maze.wide.max(1)) - 0.5;
                let at = place(f64::from(cell[0]) + f64::from(a) * 0.5 + along * f64::from(b.abs()), f64::from(cell[1]) + f64::from(b) * 0.5 + along * f64::from(a.abs()));
                let seed = &maze.seeds[((which * maze.seeds.len() as f64) as usize).min(maze.seeds.len() - 1)];
                let facing = turn.to_degrees() + if a == 0 { 0.0 } else { 90.0 } + maze.turn.real();
                grown.push(Grown { thing: decor(seed, at, facing, 1.0), wide: (long * 0.45).min(1.4) });
            }
        }
        self.grown.extend(grown);
    }

    // ---- what grows

    /// Where things in an order stand: the place, its numbers in the order, and which way they look.
    fn ordered(&self, growth: &Growth) -> Vec<([f64; 2], [i64; 2], f64)> {
        let Some((middle, turn)) = self.frame() else { return Vec::new() };
        let every = growth.every.real().max(0.4);
        let aisle = if growth.aisle > Fixed(0) { growth.aisle.real().max(0.4) } else { every };
        let reach = f64::from(self.deep.wide + self.deep.high);
        let (sin, cos) = turn.sin_cos();
        match growth.order {
            Order::Wild => Vec::new(),
            Order::Middle => vec![(middle, [0, 0], 270.0)],
            Order::Rows => {
                let (many, rows) = ((reach / every / 2.0) as i64, (reach / aisle / 2.0) as i64);
                let one = |i: i64, j: i64| {
                    let (x, y) = (i as f64 * every, (j as f64 + 0.5) * aisle);
                    ([middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos], [i, j], turn.to_degrees() + 270.0)
                };
                (-rows..rows).flat_map(|j| (-many..=many).map(move |i| one(i, j))).collect()
            }
            Order::Rings => (1..=(self.deepest / aisle) as i64).flat_map(|ring| {
                let radius = ring as f64 * aisle;
                let many = (radius * std::f64::consts::TAU / every).round().max(1.0) as i64;
                (0..many).map(move |k| {
                    let turn = (k as f64 + 0.5 * (ring % 2) as f64) / many as f64 * std::f64::consts::TAU;
                    ([middle[0] + radius * turn.cos(), middle[1] + radius * turn.sin()], [k, ring], turn.to_degrees() + 180.0)
                })
            }).collect(),
        }
    }
    fn grow(&mut self, salt: u64) {
        let origin = self.area.origin.real();
        let built: Vec<([f64; 2], f64)> = self.grown.iter().map(|one| (one.thing.at.real(), one.wide)).collect();
        let road = self.area.houses.as_ref().map(|houses| houses.width.real() / 2.0);
        // large ones first: the small ones find their places between them
        let mut layers: Vec<(usize, &Growth)> = self.area.growth.iter().enumerate().filter(|(_, growth)| !growth.seeds.is_empty()).collect();
        // and what stands in an order comes before all of them
        layers.sort_by_key(|(_, growth)| (growth.order == Order::Wild, std::cmp::Reverse((growth.order == Order::Middle, growth.every))));
        let mut stands: Vec<([f64; 2], f64)> = built;
        let mut grown = Vec::new();
        for (k, growth) in layers {
            let before = grown.len();
            let salt = salt ^ (60 + k as u64).wrapping_mul(0x9e37);
            if growth.order != Order::Wild {
                for (at, [i, j], facing) in self.ordered(growth) {
                    let h = |n: u64| part(hash(i, j, salt ^ n));
                    if grown.len() + self.grown.len() >= MOST_GROWN || !self.deep.has(at) || h(6) >= growth.share.real() {
                        continue;
                    }
                    let deep = self.deep.at(at);
                    let seed = &growth.seeds[((h(7) * growth.seeds.len() as f64) as usize).min(growth.seeds.len() - 1)];
                    let size = growth.sizes[0].real() + (growth.sizes[1].real() - growth.sizes[0].real()) * h(8);
                    let wide = (seed.radius * size).min(growth.every.real() * 0.5).min(3.0);
                    let free = deep > wide * 0.8 && self.zone(growth.zone, at, deep) > 0.5 && !self.on_a_wall(at)
                        && stands.iter().all(|(other, radius)| far(*other, at) > (radius + wide) * 0.7);
                    if free {
                        grown.push(Grown { thing: decor(seed, at, if growth.is_turned { h(9) * 360.0 } else { facing + growth.turn.real() }, size.max(0.05)), wide });
                        if let Some(seed) = growth.with.get((h(10) * growth.with.len() as f64) as usize) {
                            grown.push(Grown { thing: decor(seed, at, h(11) * 360.0, size.max(0.05)), wide: 0.0 });
                        }
                    }
                }
                stands.extend(grown[before..].iter().map(|one: &Grown| (one.thing.at.real(), one.wide)));
                continue;
            }
            let every = growth.every.real().max(0.4);
            let net = every * 0.75;
            let (share, clumps) = (growth.share.real().clamp(0.0, 1.0), growth.clumps.real().clamp(0.0, 1.0));
            // a place, how much it wants to be taken, and its own numbers
            let one = |i: i64, j: i64| {
                let h = |n: u64| part(hash(i, j, salt ^ n));
                ([origin[0] + (i as f64 + h(1)) * net, origin[1] + (j as f64 + h(2)) * net], h(3))
            };
            let [left, bottom] = [0, 1].map(|k| ((f64::from(self.deep.low[k]) - origin[k]) / net).floor() as i64);
            let (many_x, many_y) = ((f64::from(self.deep.wide) / net).ceil() as i64 + 1, (f64::from(self.deep.high) / net).ceil() as i64 + 1);
            let is_there = |i: i64, j: i64| -> Option<([f64; 2], f64, f64)> {
                let (at, wants) = one(i, j);
                let deep = if self.deep.has(at) { self.deep.at(at) } else { return None };
                // a wall has no ground to grow on; what lies at its foot does
                if deep <= 0.4 || growth.zone != Zone::Steep && self.on_a_wall(at) {
                    return None;
                }
                let place = [at[0] - origin[0], at[1] - origin[1]];
                let together = 1.0 - clumps + clumps * 2.0 * smooth((cloud([place[0] / 7.0, place[1] / 7.0], salt ^ 5) - 0.3) / 0.4);
                let luck = part(hash(i, j, salt ^ 6));
                (luck < share * together * self.zone(growth.zone, at, deep)).then_some((at, wants, deep))
            };
            for j in bottom..bottom + many_y {
                for i in left..left + many_x {
                    if grown.len() + self.grown.len() >= MOST_GROWN {
                        break;
                    }
                    let Some((at, wants, deep)) = is_there(i, j) else { continue };
                    // of two too near to each other stands the one that wants more: so an edit far away changes nothing here
                    let beaten = (-2..=2).any(|b| (-2..=2).any(|a| (a, b) != (0, 0) && is_there(i + a, j + b).is_some_and(|other| other.1 > wants && far(other.0, at) < every)));
                    if beaten {
                        continue;
                    }
                    let h = |n: u64| part(hash(i, j, salt ^ n));
                    let seed = &growth.seeds[((h(7) * growth.seeds.len() as f64) as usize).min(growth.seeds.len() - 1)];
                    let size = growth.sizes[0].real() + (growth.sizes[1].real() - growth.sizes[0].real()) * h(8);
                    // what it takes of the ground is less than its crown
                    let wide = (seed.radius * size).min(every * 0.5).min(1.5);
                    let free = deep > wide * 0.5 && stands.iter().all(|(other, radius)| far(*other, at) > radius + wide * 0.6)
                        && road.is_none_or(|half| self.to_a_street(at) > half + wide && self.square.is_none_or(|(middle, radius)| far(middle, at) > radius));
                    if free {
                        grown.push(Grown { thing: decor(seed, at, if growth.is_turned { h(9) * 360.0 } else { 270.0 }, size.max(0.05)), wide });
                    }
                }
            }
            stands.extend(grown[before..].iter().map(|one: &Grown| (one.thing.at.real(), one.wide)));
        }
        self.grown.extend(grown);
    }
    fn feed(&mut self, salt: u64) {
        let mut chance = Chance(salt ^ 0xbea5);
        let inside: Vec<usize> = (0..self.deep.all.len()).filter(|k| self.deep.all[*k] > 1.5 && self.wet.all[*k] < 0.2 && !self.shut_there(*k)).collect();
        for herd in &self.area.herds {
            for _ in 0..herd.many {
                let Some(k) = inside.get((chance.next() * inside.len() as f64) as usize) else { return };
                let [x, y] = self.deep.place(*k);
                let thing = Thing::unit(&herd.unit, 0, At::of(x + chance.next() - 0.5, y + chance.next() - 0.5), Angle::of(chance.next() * 360.0));
                self.grown.push(Grown { thing, wide: 0.4 });
            }
        }
    }
    fn shut_there(&self, k: usize) -> bool {
        // a wood that is shut lets its own animals live in it
        self.area.land.form != Form::Flat && self.shut[k]
    }
}
fn decor(seed: &Seed, at: [f64; 2], facing: f64, size: f64) -> Thing {
    Thing::decor(Decor { name: seed.name.clone(), variation: seed.variation, scale: Fixed::of(size), height: Fixed(0), solid: None }, At::of(at[0], at[1]), Angle::of(facing))
}
/// How far a place is from a way, and how far along the nearest one lies.
fn from_a_way(way: &[[f64; 2]], [x, y]: [f64; 2]) -> (f64, f64) {
    let (mut best, mut passed) = ((f64::MAX, 0.0), 0.0);
    for pair in way.windows(2) {
        let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let long = dx.hypot(dy);
        let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        let off = (x - ax - dx * along).hypot(y - ay - dy * along);
        if off < best.0 {
            best = (off, passed + long * along);
        }
        passed += long;
    }
    best
}
/// Drops of rain, one after another: each goes down, takes ground with it where it is fast and leaves it where it is slow.
fn wear(net: &mut Net, deep: &Net, much: f64, salt: u64) {
    let inside: Vec<usize> = (0..net.all.len()).filter(|k| deep.all[*k] > 0.0).collect();
    if inside.is_empty() || much <= 0.0 {
        return;
    }
    let mut chance = Chance(salt ^ 0xd209);
    for _ in 0..(inside.len() as f64 * much * 2.0) as usize {
        let k = inside[((chance.next() * inside.len() as f64) as usize).min(inside.len() - 1)];
        let mut at = net.place(k).map(|k| k + 0.5);
        let (mut way, mut speed, mut water, mut load) = ([0.0f64; 2], 1.0f64, 1.0f64, 0.0f64);
        for _ in 0..40 {
            let here = net.at(at);
            let down = [net.at([at[0] - 0.5, at[1]]) - net.at([at[0] + 0.5, at[1]]), net.at([at[0], at[1] - 0.5]) - net.at([at[0], at[1] + 0.5])];
            way = [0, 1].map(|k| way[k] * 0.3 + down[k] * 0.7);
            let long = way[0].hypot(way[1]);
            if long < 1e-4 {
                break;
            }
            way = way.map(|k| k / long);
            let to = [at[0] + way[0], at[1] + way[1]];
            if !net.has(to) || deep.at(to) <= 0.0 {
                break;
            }
            let falls = here - net.at(to);
            let most = (falls.max(0.02) * speed * water * 1.5).min(1.0);
            let (i, j) = ((at[0] - f64::from(net.low[0])) as i32, (at[1] - f64::from(net.low[1])) as i32);
            let (u, v) = (at[0].fract(), at[1].fract());
            let change = if falls <= 0.0 { load.min(-falls) } else if load > most { (load - most) * 0.3 } else { -((most - load) * 0.25).min(falls) };
            load -= change;
            for (a, b, part) in [(0, 0, (1.0 - u) * (1.0 - v)), (1, 0, u * (1.0 - v)), (0, 1, (1.0 - u) * v), (1, 1, u * v)] {
                if i + a < net.wide && j + b < net.high {
                    net.all[((j + b) * net.wide + i + a) as usize] += change * part;
                }
            }
            speed = (speed * speed + falls * 2.0).max(0.05).sqrt().min(3.0);
            water *= 0.96;
            at = to;
        }
    }
}
/// The cells that are walls: chance, evened out as cells live and die, then ways cut to whatever was closed in, and out of the area.
fn walls(deep: &Net, own: impl Fn([f64; 2]) -> [f64; 2], size: f64, slope: f64, salt: u64) -> Vec<bool> {
    let step = (size / 3.0).max(1.0);
    let (wide, high) = ((f64::from(deep.wide) / step).ceil() as i32, (f64::from(deep.high) / step).ceil() as i32);
    let place = |i: i32, j: i32| [f64::from(deep.low[0]) + (f64::from(i) + 0.5) * step, f64::from(deep.low[1]) + (f64::from(j) + 0.5) * step];
    let is_in = |i: i32, j: i32| (0..wide).contains(&i) && (0..high).contains(&j) && deep.at(place(i, j)) > 0.0;
    let index = |i: i32, j: i32| (j * wide + i) as usize;
    let mut wall: Vec<bool> = (0..wide * high).map(|k| {
        let (i, j) = (k % wide, k / wide);
        let at = own(place(i, j)).map(|k| (k / step).round() as i64);
        is_in(i, j) && (deep.at(place(i, j)) < slope.min(step * 1.2) || part(hash(at[0], at[1], salt ^ 8)) < 0.46)
    }).collect();
    for _ in 0..4 {
        wall = (0..wide * high).map(|k| {
            let (i, j) = (k % wide, k / wide);
            let near = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).filter(|(a, b)| !is_in(i + a, j + b) || wall[index(i + a, j + b)]).count();
            is_in(i, j) && near >= 5
        }).collect();
    }
    // the rooms, the largest first; a way is cut from each other one to it, and two ways out
    let mut rooms: Vec<Vec<(i32, i32)>> = Vec::new();
    let mut seen = vec![false; wall.len()];
    for k in 0..wide * high {
        let first = (k % wide, k / wide);
        if !is_in(first.0, first.1) || wall[k as usize] || seen[k as usize] {
            continue;
        }
        let (mut room, mut next) = (Vec::new(), vec![first]);
        seen[k as usize] = true;
        while let Some((i, j)) = next.pop() {
            room.push((i, j));
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (i, j) = (i + a, j + b);
                if is_in(i, j) && !wall[index(i, j)] && !seen[index(i, j)] {
                    seen[index(i, j)] = true;
                    next.push((i, j));
                }
            }
        }
        rooms.push(room);
    }
    rooms.sort_by_key(|room| std::cmp::Reverse(room.len()));
    if let Some(largest) = rooms.first().cloned() {
        let mut cut = |mut from: (i32, i32), to: (i32, i32)| {
            while from != to {
                wall[index(from.0, from.1)] = false;
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                if dx.abs() >= dy.abs() { from.0 += dx.signum() } else { from.1 += dy.signum() }
            }
        };
        let near = |to: &[(i32, i32)], (i, j): (i32, i32)| to.iter().copied().min_by_key(|(a, b)| (a - i).pow(2) + (b - j).pow(2)).unwrap_or((i, j));
        for room in &rooms[1..] {
            let from = room[room.len() / 2];
            let to = near(&largest, from);
            cut(near(room, to), to);
        }
        let edge: Vec<(i32, i32)> = (0..wide * high).map(|k| (k % wide, k / wide)).filter(|(i, j)| is_in(*i, *j) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| !is_in(i + a, j + b))).collect();
        for k in 0..2 {
            if edge.is_empty() {
                break;
            }
            let from = edge[(part(hash(k, 0, salt ^ 10)) * edge.len() as f64) as usize % edge.len()];
            // the two lie on opposite sides
            let from = if k == 0 { from } else { let first = edge[(part(hash(0, 0, salt ^ 10)) * edge.len() as f64) as usize % edge.len()]; edge.iter().copied().max_by_key(|(a, b)| (a - first.0).pow(2) + (b - first.1).pow(2)).unwrap_or(from) };
            cut(from, near(&largest, from));
        }
    }
    (0..deep.all.len()).map(|k| {
        let [x, y] = deep.place(k);
        let (i, j) = (((x + 0.5 - f64::from(deep.low[0])) / step) as i32, ((y + 0.5 - f64::from(deep.low[1])) / step) as i32);
        (0..wide).contains(&i) && (0..high).contains(&j) && wall[index(i, j)]
    }).collect()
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
