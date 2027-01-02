//! The ground of the whole map at once: hills out of a map of noise, what rain and slides make of any ground, and textures laid over it by how steep,
//! how high and how hollow it is. It changes the hand's own work and is one step of it; while the numbers are being chosen it is made anew each time
//! from what lay there before. What stands on the map already keeps its ground.
use crate::{
    area::{above, hash, part, Net},
    history::Step,
    lines::{far, smooth, Course},
    paint::{parts, whole, Coat, Paint, BLOCK, POINTS, SIDE, WHOLE},
    place::{At, Symmetry},
    project::{Project, What},
    relief::{Pass, Relief, HIGHEST, LOWEST, PARTS},
};
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BinaryHeap};

/// 0 to 1, about one cell from hill to hill. Slopes at the corners of its net and not heights: nothing of the net itself is seen in it.
fn noise([x, y]: [f64; 2], salt: u64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let at = |a: i64, b: i64| {
        let (sin, cos) = (part(hash(i as i64 + a, j as i64 + b, salt)) * std::f64::consts::TAU).sin_cos();
        (u - a as f64) * cos + (v - b as f64) * sin
    };
    let (s, t) = (ease(u), ease(v));
    let is = (at(0, 0) * (1.0 - s) + at(1, 0) * s) * (1.0 - t) + (at(0, 1) * (1.0 - s) + at(1, 1) * s) * t;
    (is * 0.72 + 0.5).clamp(0.0, 1.0)
}
/// The next finer noise lies turned over the one before.
fn finer([x, y]: [f64; 2]) -> [f64; 2] {
    [x * 1.62 - y * 1.21 + 17.3, x * 1.21 + y * 1.62 - 9.1]
}
fn many(mut place: [f64; 2], octaves: usize, salt: u64, how: impl Fn(f64) -> f64) -> f64 {
    let (mut sum, mut strength, mut whole) = (0.0, 1.0, 0.0);
    for k in 0..octaves {
        sum += strength * how(noise(place, salt.wrapping_add(k as u64 * 101)));
        whole += strength;
        (place, strength) = (finer(place), strength * 0.48);
    }
    sum / whole
}
fn cloud(place: [f64; 2], salt: u64) -> f64 {
    many(place, 4, salt, |is| is)
}
/// What the noise is made into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Make {
    #[default]
    Hills,
    Ridges,
    /// Long waves, one side of them steeper.
    Dunes,
    /// Steps one can stand on, one above the other.
    Terraces,
    /// Even ground, cut by winding valleys.
    Canyons,
}
impl Make {
    pub const ALL: [Self; 5] = [Self::Hills, Self::Ridges, Self::Dunes, Self::Terraces, Self::Canyons];
    /// 0 to 1 at a place, one of the shapes about one cell wide.
    fn at(self, place: [f64; 2], detail: f64, bend: f64, salt: u64) -> f64 {
        // the noise goes up and down twice in what is one hill for the eye
        let [x, y] = place.map(|k| k * 0.62);
        let off = |salt: u64| (many([x * 0.8, y * 0.8], 2, salt, |is| is) - 0.5) * 2.2 * bend;
        let [x, y] = [x + off(salt ^ 0x51), y + off(salt ^ 0x52)];
        let fine = |plain: f64| plain + (many([x * 3.1, y * 3.1], 3, salt ^ 0x53, |is| is) - 0.5) * 0.3 * detail;
        let wider = |is: f64| ((is - 0.5) * 1.5 + 0.5).clamp(0.0, 1.0);
        match self {
            Self::Hills => fine(noise([x, y], salt) * 0.75 + noise(finer([x, y]), salt ^ 0x54) * 0.25),
            Self::Ridges => fine(many([x * 0.8, y * 0.8], 2, salt, |is| (1.0 - (is * 2.0 - 1.0).abs() * 1.7).max(0.0).powf(1.6)) * 0.75 + noise([x * 0.6, y * 0.6], salt ^ 0x54) * 0.5),
            Self::Dunes => {
                // they lie across a wind that is the same for the whole map
                let turn = part(hash(1, 1, salt ^ 0x55)) * std::f64::consts::TAU;
                let along = (x * turn.cos() + y * turn.sin()) * 1.5 + (noise([x * 0.8, y * 0.8], salt ^ 0x56) - 0.5) * 2.0;
                let part = along.rem_euclid(1.0);
                let wave = if part < 0.68 { smooth(part / 0.68) } else { smooth((1.0 - part) / 0.32) };
                fine(wave * (0.3 + 0.7 * wider(noise([x * 0.7, y * 0.7], salt ^ 0x57))))
            }
            Self::Terraces => {
                let high = fine(noise([x * 0.9, y * 0.9], salt) * 0.8 + noise(finer([x, y]), salt ^ 0x54) * 0.2);
                stepped(wider(high) * 3.99, 0.3) / 4.0
            }
            Self::Canyons => {
                let valley = (noise([x * 0.8, y * 0.8], salt) * 2.0 - 1.0).abs();
                fine(smooth((valley - 0.04) / 0.34))
            }
        }
    }
}
/// Even at whole numbers, `part` of the way from one to the next goes up.
fn stepped(high: f64, part: f64) -> f64 {
    high.floor() + smooth((high - high.floor() - 0.5) / part + 0.5)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolling {
    pub make: Make,
    /// Cells from the lowest place of the noise to the highest; 0: no noise.
    pub height: f64,
    /// How much of that lies below the ground as it was, 0 to 1.
    pub sunk: f64,
    /// Cells from one hill to the next.
    pub size: f64,
    /// 0 to 1.
    pub detail: f64,
    pub bend: f64,
    pub seed: u32,
}
impl Default for Rolling {
    fn default() -> Self {
        Self { make: Make::Hills, height: 2.0, sunk: 0.35, size: 22.0, detail: 0.5, bend: 0.4, seed: 1 }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    /// 0 to 1: rain, that cuts valleys and lays down below what it has carried off.
    pub rain: f64,
    /// 0 to 1: what is too steep slides down.
    pub slides: f64,
}
/// A texture and where it lies. Every limit is soft; between two layers there is never a sharp line unless `soft` is 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub texture: String,
    /// 0 to 1: how much of the ground it may lie on is covered, in spots.
    pub share: f64,
    /// Cells from one spot to the next.
    pub size: f64,
    /// Cells up for one cell of way: from, to. 1 is 45 degrees.
    pub steep: [f64; 2],
    /// In cells: the game's flat ground lies at 8.
    pub high: [f64; 2],
    /// Above 0: only in hollows, below 0: only on what stands out; 0: both.
    pub hollow: f64,
    /// 0 to 1.
    pub soft: f64,
    /// 0 to 1: how much of what lies under it is covered.
    pub force: f64,
}
/// As far as a limit of a layer goes: that is none.
pub const ANY: [f64; 2] = [-99.0, 99.0];
impl Default for Layer {
    fn default() -> Self {
        Self { texture: String::new(), share: 1.0, size: 12.0, steep: ANY, high: ANY, hollow: 0.0, soft: 0.5, force: 1.0 }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sculpt {
    pub rolling: Rolling,
    pub weather: Weather,
    /// One after the other over the ground.
    pub layers: Vec<Layer>,
    /// Steeper than that nobody walks; none: the way stays as it was.
    pub shut: Option<f64>,
}
/// Everything the ground is made of again and again while the numbers are chosen. It is whole by itself: another thread may do the work.
#[derive(Clone)]
pub struct Bed {
    wide: i32,
    high: i32,
    /// Of the ground below, row by row from its lower left corner; none: not there.
    below: Vec<Option<i32>>,
    relief: Relief,
    paint: Paint,
    symmetry: Symmetry,
    middle: At,
    /// 1: free, 0: what stands there keeps its ground.
    free: Vec<f64>,
}
/// Cells from what keeps its ground to where the new one is whole.
const MARGIN: f64 = 5.0;
/// Of the game's cliffs: between two corners it goes so far up only where there is one.
const SHEER: f64 = 1.4;

impl Bed {
    /// `size`: corners from side to side; `below`: as for the brush.
    pub fn new(project: &Project, size: [i32; 2], below: &dyn Fn(i32, i32) -> Option<i32>) -> Self {
        let [wide, high] = size;
        let corners = || (0..wide * high).map(|k| [k % wide, k / wide]);
        let mut discs: Vec<([f64; 2], f64)> = Vec::new();
        if let Some(own) = &project.own {
            discs.extend(own.cores.iter().map(|at| (at.real(), 8.0)).chain(own.starts.iter().map(|at| (at.real(), 5.0))));
        }
        for (_, thing) in project.things() {
            match &thing.what {
                What::Decor(_) => {}
                What::Camp(camp) => discs.push((thing.at.real(), camp.radius.real() + 2.0)),
                What::Unit(name) => discs.push((thing.at.real(), if name.starts_with("Town") || name.contains("Core") { 4.0 } else { 1.5 })),
                What::Hero(_) => discs.push((thing.at.real(), 1.5)),
            }
        }
        // only near each of them: a large map has thousands of corners
        let mut near = vec![f64::MAX; (wide * high) as usize];
        let mut keep = |left: f64, bottom: f64, right: f64, top: f64, how: &dyn Fn([f64; 2]) -> f64| {
            for y in (bottom.floor() as i32).max(0)..=(top.ceil() as i32).min(high - 1) {
                for x in (left.floor() as i32).max(0)..=(right.ceil() as i32).min(wide - 1) {
                    let one = &mut near[(y * wide + x) as usize];
                    *one = one.min(how([x, y].map(f64::from)));
                }
            }
        };
        for (at, radius) in discs {
            let reach = radius + MARGIN;
            keep(at[0] - reach, at[1] - reach, at[0] + reach, at[1] + reach, &|place| far(place, at) - radius);
        }
        for (_, line) in project.lines() {
            let half = line.width.real() / 2.0 + if line.course == Course::River { line.soft.real() + 1.0 } else { 0.5 };
            let own = line.way();
            let mut ways = vec![own.clone()];
            if line.symmetry != Symmetry::None {
                ways.push(own.iter().map(|[x, y]| line.symmetry.place(At::of(*x, *y), project.middle).real()).collect());
            }
            for pair in ways.iter().flat_map(|way| way.windows(2)) {
                let ([ax, ay], [bx, by], reach) = (pair[0], pair[1], half + MARGIN);
                let (dx, dy) = (bx - ax, by - ay);
                keep(ax.min(bx) - reach, ay.min(by) - reach, ax.max(bx) + reach, ay.max(by) + reach, &|[x, y]| {
                    let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                    (x - ax - dx * along).hypot(y - ay - dy * along) - half
                });
            }
        }
        for (_, area) in project.areas().filter(|(_, area)| area.houses.is_some()) {
            for side in [Symmetry::None, area.symmetry] {
                let way: Vec<[f64; 2]> = area.outline().into_iter().map(|[x, y]| side.place(At::of(x, y), project.middle).real()).collect();
                let of = |k: usize| (way.iter().map(|at| at[k]).fold(f64::MAX, f64::min) - MARGIN, way.iter().map(|at| at[k]).fold(f64::MIN, f64::max) + MARGIN);
                if !way.is_empty() {
                    keep(of(0).0, of(1).0, of(0).1, of(1).1, &|place| -crate::area::depth_in(&way, place));
                }
            }
        }
        Self {
            wide, high,
            below: corners().map(|[x, y]| below(x, y)).collect(),
            relief: project.relief.clone(), paint: project.paint.clone(), symmetry: project.symmetry, middle: project.middle,
            free: near.into_iter().map(|far| smooth(far / MARGIN)).collect(),
        }
    }
    pub fn size(&self) -> [i32; 2] {
        [self.wide, self.high]
    }
    fn k(&self, x: i32, y: i32) -> Option<usize> {
        ((0..self.wide).contains(&x) && (0..self.high).contains(&y)).then(|| (y * self.wide + x) as usize)
    }
    fn net(&self) -> Net {
        Net::new([0, 0], self.wide, self.high)
    }
    /// The heights as they were, in cells. Where the map has none: as its floor.
    fn heights(&self) -> Net {
        self.net().of(|[x, y], k| f64::from(self.below[k].map_or(8 * PARTS, |is| is + self.relief.height(x as i32, y as i32))) / f64::from(PARTS))
    }
    /// How much of a place's own number counts there, and how much of the other side's: together they are the same on both sides without a seam.
    fn sides(&self, [x, y]: [f64; 2], band: f64) -> ([f64; 2], [f64; 2]) {
        let [mx, my] = self.middle.real();
        let (x, y) = (x - mx, y - my);
        let (aside, other) = match self.symmetry {
            Symmetry::None => return ([1.0, 0.0], [0.0; 2]),
            Symmetry::Turn => (x, [-x, -y]),
            Symmetry::LeftRight => (x, [-x, y]),
            Symmetry::UpDown => (y, [x, -y]),
            Symmetry::Rising => (x - y, [y, x]),
            Symmetry::Falling => (x + y, [-y, -x]),
        };
        let t = aside / (2.0 * band.max(0.1));
        ([smooth(0.5 - t), smooth(0.5 + t)], [other[0] + mx, other[1] + my])
    }
    fn even(&self, place: [f64; 2], band: f64, how: impl Fn([f64; 2]) -> f64) -> f64 {
        let ([own, others], other) = self.sides(place, band);
        (if own > 0.0 { own * how(place) } else { 0.0 }) + (if others > 0.0 { others * how(other) } else { 0.0 })
    }
    /// The map of noise itself, 0 to 1 at every corner.
    fn noise(&self, rolling: &Rolling) -> Net {
        let size = rolling.size.max(3.0);
        let salt = u64::from(rolling.seed).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5c01;
        let mut net = self.net().of(|place, _| self.even(place, size * 0.4, |[x, y]| rolling.make.at([x / size, y / size], rolling.detail.clamp(0.0, 1.0), rolling.bend.clamp(0.0, 1.0), salt)));
        // the height that was asked for is the one that comes, whatever the noise is like here
        let mut all = net.all.clone();
        all.sort_by(f64::total_cmp);
        let of = |part: f64| all[((all.len() - 1) as f64 * part) as usize];
        let (low, high) = (of(0.01), of(0.99));
        net.all.iter_mut().for_each(|one| *one = ((*one - low) / (high - low).max(1e-6)).clamp(0.0, 1.0));
        net
    }
    /// ... as a picture, white where it is high; its first row is the upper one.
    pub fn picture(&self, rolling: &Rolling, wide: usize) -> ([usize; 2], Vec<u8>) {
        let net = self.noise(rolling);
        let scale = f64::from(self.wide - 1) / wide as f64;
        let high = (f64::from(self.high - 1) / scale).round().max(1.0) as usize;
        let pixels = (0..wide * high).map(|k| (net.at([((k % wide) as f64 + 0.5) * scale, f64::from(self.high - 1) - ((k / wide) as f64 + 0.5) * scale]) * 255.0) as u8).collect();
        ([wide, high], pixels)
    }
    /// The hand's work with all of it in it. `layer`: which of its eight the set of a block has for each of the layers; none: that is not the map, or it has none.
    pub fn sculpt(&self, sculpt: &Sculpt, layer: &(dyn Fn([i32; 2], usize) -> Option<u8> + Sync)) -> (Relief, Paint) {
        let was = self.heights();
        let mut now = Net { all: was.all.clone(), ..self.net() };
        let is_rolling = sculpt.rolling.height > 0.0;
        if is_rolling {
            let noise = self.noise(&sculpt.rolling);
            for (k, one) in now.all.iter_mut().enumerate() {
                *one += (noise.all[k] - sculpt.rolling.sunk.clamp(0.0, 1.0)) * sculpt.rolling.height * self.free[k];
            }
        }
        let Weather { rain, slides } = sculpt.weather;
        if rain > 0.0 || slides > 0.0 {
            let before = Net { all: now.all.clone(), ..self.net() };
            // a wall of the game's stays: the rain does not wash it down
            let may: Vec<f64> = (0..now.all.len()).map(|k| if self.below[k].is_none() || self.is_sheer(&before, k) { 0.0 } else { self.free[k] }).collect();
            slide(&mut now, &may, slides);
            wash(&mut now, &may, rain, u64::from(sculpt.rolling.seed) ^ 0xd209);
            // the last word is the slides': the rain leaves edges of one cell
            slide(&mut now, &may, rain.max(slides) * 0.2);
            let off = Net { all: now.all.iter().zip(&before.all).map(|(now, was)| now - was).collect(), ..self.net() };
            now.all = (0..off.all.len()).map(|k| before.all[k] + self.even(off.place(k), 4.0, |place| off.at(place))).collect();
        }
        let mut relief = self.relief.clone();
        if is_rolling || rain > 0.0 || slides > 0.0 {
            self.lay(&mut relief, &was, &now);
            if let Some(most) = sculpt.shut {
                self.shut(&mut relief, &was, most);
            }
        }
        let paint = if sculpt.layers.iter().any(|layer| !layer.texture.is_empty() && layer.force > 0.0) { self.dress(&relief, sculpt, layer) } else { self.paint.clone() };
        (relief, paint)
    }
    fn is_sheer(&self, net: &Net, k: usize) -> bool {
        let (x, y) = (k as i32 % self.wide, k as i32 / self.wide);
        (-1..=1).flat_map(|j| (-1..=1).map(move |i| (x + i, y + j))).filter_map(|(x, y)| self.k(x, y)).any(|other| (net.all[other] - net.all[k]).abs() > SHEER && self.is_wall(k, other))
    }
    /// By the ground below alone: what the hand has raised may be washed.
    fn is_wall(&self, a: usize, b: usize) -> bool {
        self.below[a].zip(self.below[b]).is_some_and(|(a, b)| f64::from((a - b).abs()) / f64::from(PARTS) > SHEER)
    }
    fn lay(&self, relief: &mut Relief, was: &Net, now: &Net) {
        for (k, below) in self.below.iter().enumerate() {
            let (x, y) = (k as i32 % self.wide, k as i32 / self.wide);
            let (Some(below), off) = (below, now.all[k] - was.all[k]) else { continue };
            let by = (off * f64::from(PARTS)).round() as i32;
            if by != 0 {
                let is = below + self.relief.height(x, y);
                // the ground's own height may lie beyond: it is not pulled in, it only goes no further
                relief.set_height(x, y, (is + by).clamp(LOWEST.min(is), HIGHEST.max(is)) - below);
            }
        }
    }
    fn total(&self, relief: &Relief) -> Net {
        self.net().of(|[x, y], k| f64::from(self.below[k].map_or(8 * PARTS, |is| is + relief.height(x as i32, y as i32))) / f64::from(PARTS))
    }
    /// Only what this has made steep: the game's own cliffs say themselves who goes there.
    fn shut(&self, relief: &mut Relief, was: &Net, most: f64) {
        let now = self.total(relief);
        for y in 0..self.high - 1 {
            for x in 0..self.wide - 1 {
                let all = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[i, j]| ((y + j) * self.wide + x + i) as usize);
                if all.iter().any(|k| self.below[*k].is_none()) || self.relief.pass(x, y) != Pass::Own {
                    continue;
                }
                if tilt(all.map(|k| now.all[k])) > most && tilt(all.map(|k| was.all[k])) <= most {
                    relief.set_pass(x, y, Pass::Shut);
                }
            }
        }
        // a cell alone in the open would only catch the feet
        let shut = |relief: &Relief, x: i32, y: i32| relief.pass(x, y) == Pass::Shut;
        let alone: Vec<[i32; 2]> = (0..self.wide * self.high).map(|k| [k % self.wide, k / self.wide]).filter(|[x, y]| {
            self.relief.pass(*x, *y) == Pass::Own && shut(relief, *x, *y) && [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().filter(|[i, j]| shut(relief, x + i, y + j)).count() == 0
        }).collect();
        alone.into_iter().for_each(|[x, y]| relief.set_pass(x, y, Pass::Own));
    }
    fn dress(&self, relief: &Relief, sculpt: &Sculpt, layer: &(dyn Fn([i32; 2], usize) -> Option<u8> + Sync)) -> Paint {
        let height = self.total(relief);
        let of = |x: f64, y: f64| height.at([x, y]);
        let steep = self.net().of(|[x, y], _| (of(x + 1.0, y) - of(x - 1.0, y)).hypot(of(x, y + 1.0) - of(x, y - 1.0)) / 2.0);
        // how much lower it lies than what is around it, two and four cells away
        let hollow = self.net().of(|[x, y], _| {
            let ring = |r: f64| [[r, 0.0], [-r, 0.0], [0.0, r], [0.0, -r], [r * 0.7, r * 0.7], [-r * 0.7, r * 0.7], [r * 0.7, -r * 0.7], [-r * 0.7, -r * 0.7]].iter().map(|[i, j]| of(x + i, y + j)).sum::<f64>() / 8.0;
            (ring(2.0) + ring(4.0)) / 2.0 - of(x, y)
        });
        let salt = u64::from(sculpt.rolling.seed).wrapping_mul(0x2545_f491_4f6c_dd1d) ^ 0xd1e5;
        struct Lies<'a> {
            of: &'a Layer,
            k: usize,
            salt: u64,
            /// The strength of its noise above which it lies.
            line: f64,
        }
        let spot = |layer: &Layer, salt: u64, place: [f64; 2]| {
            let size = layer.size.max(1.0);
            self.even(place, size * 0.5, |[x, y]| cloud([x / size, y / size], salt))
        };
        let all: Vec<Lies> = sculpt.layers.iter().enumerate().filter(|(_, layer)| !layer.texture.is_empty() && layer.force > 0.0 && layer.share > 0.0).map(|(k, of)| {
            let salt = salt ^ (31 + k as u64 * 7);
            let line = above(of.share, (0..self.wide * self.high).step_by(3).map(|k| spot(of, salt, [f64::from(k % self.wide), f64::from(k / self.wide)])));
            Lies { of, k, salt, line }
        }).collect();
        let blocks: Vec<[i32; 2]> = (0..self.high / BLOCK + 1).flat_map(|y| (0..self.wide / BLOCK + 1).map(move |x| [x, y])).collect();
        let one = |block: [i32; 2]| -> Option<Option<Coat>> {
            let there: Vec<(&Lies, usize)> = all.iter().filter_map(|lies| Some((lies, usize::from(layer(block, lies.k)? & 7)))).collect();
            if there.is_empty() {
                return None;
            }
            let was = self.paint.coat(block);
            let points = (0..SIDE * SIDE).map(|k| {
                let place = [block[0] * SIDE + k % SIDE, block[1] * SIDE + k / SIDE].map(|k| (f64::from(k) + 0.5) / f64::from(POINTS));
                let before = was.map_or(0, |coat| coat.points()[k as usize]);
                let (steep, high, hollow) = (steep.at(place), height.at(place), hollow.at(place));
                let mut share: Option<[f32; 9]> = None;
                let mut rough = None;
                for (Lies { of, salt, line, .. }, layer) in &there {
                    let soft = of.soft.clamp(0.0, 1.0);
                    // each as a number that is 0 on the limit, and 1 as far inside as the softness reaches
                    let within = |is: f64, [from, to]: [f64; 2], reach: f64| ((is - from) / reach).min((to - is) / reach);
                    let mut inside = within(steep, of.steep, 0.1 + 0.6 * soft).min(within(high, of.high, 0.15 + 0.9 * soft));
                    if of.hollow != 0.0 {
                        inside = inside.min((hollow * of.hollow.signum() - 0.25 * of.hollow.abs()) / (0.05 + 0.3 * soft));
                    }
                    if inside < -1.5 {
                        continue;
                    }
                    if of.share < 1.0 {
                        inside = inside.min((spot(of, *salt, place) - line) / (0.01 + 0.16 * soft));
                    }
                    // the one runs into the other in tongues and crumbs, as wide as the edge is soft
                    let rough = *rough.get_or_insert_with(|| self.even(place, 3.0, |[x, y]| noise([x * 0.9, y * 0.9], salt ^ 3) * 0.5 + noise([x * 2.3, y * 2.3], salt ^ 4) * 0.5) - 0.5);
                    let by = (smooth((inside + rough * 1.1) / 2.0 + 0.5) * of.force.clamp(0.0, 1.0)) as f32;
                    if by <= 0.0 {
                        continue;
                    }
                    let is = share.get_or_insert_with(|| {
                        let parts = parts(before);
                        let left = WHOLE - parts.iter().sum::<i32>();
                        std::array::from_fn(|k| parts.get(k).map_or(left, |part| *part) as f32)
                    });
                    is.iter_mut().for_each(|share| *share *= 1.0 - by);
                    is[*layer] += WHOLE as f32 * by;
                }
                share.map_or(before, whole)
            }).collect();
            Some(Coat::of(points))
        };
        let many = std::thread::available_parallelism().map_or(2, |many| many.get()).clamp(1, 6);
        let coats: Vec<([i32; 2], Option<Coat>)> = std::thread::scope(|scope| {
            let (one, blocks) = (&one, &blocks);
            let all: Vec<_> = (0..many).map(|n| scope.spawn(move || blocks.iter().skip(n).step_by(many).filter_map(|block| Some((*block, one(*block)?))).collect::<Vec<_>>())).collect();
            all.into_iter().flat_map(|one| one.join().unwrap_or_default()).collect()
        });
        let mut paint = self.paint.clone();
        coats.into_iter().for_each(|(block, coat)| paint.put(block, coat.as_ref()));
        paint
    }
}
/// How far up a cell goes for one cell of way.
fn tilt([a, b, c, d]: [f64; 4]) -> f64 {
    ((b + c - a - d) / 2.0).hypot((c + d - a - b) / 2.0)
}

/// Rain: all of it runs off to the sides of the net, brooks meet, and the more water goes over a place, the deeper it is cut. What has no way out
/// fills up until it has one. `may`: how much of that counts at a corner.
pub(crate) fn wash(net: &mut Net, may: &[f64], much: f64, salt: u64) {
    if much <= 0.0 || may.iter().all(|may| *may <= 0.0) {
        return;
    }
    const NEAR: [(i32, i32, f64); 8] = [(1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, std::f64::consts::SQRT_2), (-1, 1, std::f64::consts::SQRT_2), (1, -1, std::f64::consts::SQRT_2), (-1, -1, std::f64::consts::SQRT_2)];
    let (wide, high) = (net.wide, net.high);
    let near = |k: usize| NEAR.iter().filter_map(move |(i, j, long)| {
        let (x, y) = (k as i32 % wide + i, k as i32 / wide + j);
        ((0..wide).contains(&x) && (0..high).contains(&y)).then(|| ((y * wide + x) as usize, *long))
    });
    let count = net.all.len();
    let times = (3.0 + much * 9.0).round() as usize;
    for time in 0..times {
        // a pebble here and there: the water does not go straight down the net
        let salt = salt ^ (time as u64 / 3 + 1);
        let bed: Vec<f64> = (0..count).map(|k| { let [x, y] = net.place(k); net.all[k] + (noise([x / 2.7, y / 2.7], salt) - 0.5) * 0.3 }).collect();
        // from the sides inwards, always on from the lowest place that is reached
        let mut full = vec![f64::MAX; count];
        let mut order: Vec<usize> = Vec::with_capacity(count);
        let mut to: Vec<(usize, f64)> = (0..count).map(|k| (k, 1.0)).collect();
        let mut next: BinaryHeap<Reverse<(Up, usize)>> = BinaryHeap::new();
        for k in (0..count).filter(|k| { let (x, y) = (*k as i32 % wide, *k as i32 / wide); x == 0 || y == 0 || x == wide - 1 || y == high - 1 }) {
            full[k] = bed[k];
            next.push(Reverse((Up(bed[k]), k)));
        }
        while let Some(Reverse((Up(level), k))) = next.pop() {
            order.push(k);
            for (other, _) in near(k) {
                if full[other] == f64::MAX {
                    full[other] = bed[other].max(level + 1e-6);
                    next.push(Reverse((Up(full[other]), other)));
                }
            }
            let down = near(k).filter(|(other, _)| full[*other] < level).max_by(|a, b| ((level - full[a.0]) / a.1).total_cmp(&((level - full[b.0]) / b.1)));
            to[k] = down.unwrap_or((k, 1.0));
        }
        let mut water = vec![1.0f64; count];
        for k in order.iter().rev().filter(|k| to[**k].0 != **k) {
            water[to[*k].0] += water[*k];
        }
        for k in order {
            let (down, long) = to[k];
            if down == k || may[k] <= 0.0 {
                continue;
            }
            let off = net.all[down] - net.all[k];
            net.all[k] += if off < 0.0 {
                let cut = 0.034 * (water[k].min(900.0) - 1.0).max(0.0).sqrt() / long;
                off * cut / (1.0 + cut) * may[k]
            } else {
                off.min(0.25) * 0.25 * may[k]
            };
        }
        // the banks creep after
        let was = net.all.clone();
        for k in (0..count).filter(|k| may[*k] > 0.0) {
            let (sum, all) = near(k).fold((0.0, 0.0), |(sum, all), (other, long)| (sum + was[other] / long, all + 1.0 / long));
            net.all[k] += (sum / all - was[k]) * 0.09 * may[k];
        }
    }
}
#[derive(PartialEq)]
struct Up(f64);
impl Eq for Up {}
impl PartialOrd for Up {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Up {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}
/// What is steeper than ground can lie goes down to the lower neighbours, a part of it each time.
pub(crate) fn slide(net: &mut Net, may: &[f64], much: f64) {
    if much <= 0.0 {
        return;
    }
    let much = much.min(1.0);
    let lies = 0.95 - 0.7 * much;
    (0..(4.0 + much * 20.0) as usize).for_each(|_| slide_by(net, may, lies));
}
/// ... once: the brush comes again and again by itself.
pub(crate) fn slide_once(net: &mut Net, may: &[f64], much: f64) {
    slide_by(net, may, 0.95 - 0.7 * much.clamp(0.0, 1.0));
}
fn slide_by(net: &mut Net, may: &[f64], lies: f64) {
    const NEAR: [(i32, i32, f64); 8] = [(1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, std::f64::consts::SQRT_2), (-1, 1, std::f64::consts::SQRT_2), (1, -1, std::f64::consts::SQRT_2), (-1, -1, std::f64::consts::SQRT_2)];
    {
        let was = net.all.clone();
        for y in 0..net.high {
            for x in 0..net.wide {
                let k = (y * net.wide + x) as usize;
                if may[k] <= 0.0 {
                    continue;
                }
                let lower: Vec<(usize, f64)> = NEAR.iter().filter_map(|(i, j, long)| {
                    let (x, y) = (x + i, y + j);
                    let other = ((0..net.wide).contains(&x) && (0..net.high).contains(&y)).then(|| (y * net.wide + x) as usize)?;
                    let over = was[k] - was[other] - lies * long;
                    (over > 0.0 && may[other] > 0.0).then_some((other, over))
                }).collect();
                let Some(most) = lower.iter().map(|one| one.1).reduce(f64::max) else { continue };
                let sum: f64 = lower.iter().map(|one| one.1).sum();
                let goes = most * 0.4;
                for (other, over) in &lower {
                    let by = goes * over / sum * may[k].min(may[*other]);
                    net.all[*other] += by;
                    net.all[k] -= by;
                }
            }
        }
    }
}

impl Project {
    /// The hand's work is this one while the numbers are being chosen: no step yet.
    pub fn sculpted(&mut self, (relief, paint): (Relief, Paint)) {
        (self.relief, self.paint) = (relief, paint);
    }
    /// All that has become of the hand's work since it was so is one step. False: nothing has.
    pub fn settled(&mut self, (relief, paint): &(Relief, Paint), name: &str) -> bool {
        let (land, paint) = (self.relief.patches(relief), self.paint.dyes(paint));
        let has = !land.is_empty() || !paint.is_empty();
        if has {
            self.history.push(Step { land, paint, ..Step::named(name) });
        }
        has
    }
}
/// Where a shape of the brush is asked for beyond one place: what each of them has there, the stronger ones more. So both sides get the same.
pub(crate) fn mixed(all: impl Iterator<Item = (i32, f64)>) -> Option<(i32, f64)> {
    let (mut most, mut sum, mut value) = (0, 0.0, 0.0);
    for (part, is) in all.filter(|one| one.0 > 0) {
        most = most.max(part);
        sum += f64::from(part);
        value += f64::from(part) * is;
    }
    (most > 0).then(|| (most, value / sum))
}
/// The numbers of a brush that grows hills out of noise: from -1 to 1.
pub(crate) fn rough([x, y]: [f64; 2], size: f64, seed: u32) -> f64 {
    let salt = u64::from(seed).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x70f;
    (cloud([x / size, y / size], salt) - 0.5) * 3.0
}
pub(crate) fn terrace(high: f64, step: f64) -> f64 {
    stepped(high / step, 0.3) * step
}
/// The blocks that a map of so many corners has a layer for: by the names each set has. For `Bed::sculpt`.
pub fn layers_of(layers: &[Layer], names: &[String], sets: &BTreeMap<[i32; 2], usize>) -> impl Fn([i32; 2], usize) -> Option<u8> + Sync {
    let of: Vec<Vec<Option<u8>>> = layers.iter().map(|layer| names.chunks(8).map(|set| set.iter().position(|name| !name.is_empty() && name.eq_ignore_ascii_case(&layer.texture)).map(|k| k as u8)).collect()).collect();
    let sets = sets.clone();
    move |block, layer| of.get(layer)?.get(*sets.get(&block)?).copied().flatten()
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
