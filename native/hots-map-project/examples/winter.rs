//! «Новогодняя долина — Ледяная корона»: a winter arena of three lanes with its forts and camps, a square with a Christmas tree, a frozen lake, a nest one rides from and caves for training under it all.
//! It is drawn here with what the editor draws with, so that everything in it can be moved and changed there: `winter INDEX.json FOLDER`
//! INDEX.json: the catalogue of the client (sizes of the decorations), FOLDER: where the map is kept.
//!
//! How far the towns are from each other, how their gates, towers and walls stand: measured on the game's own battlegrounds (docs/handover/map-editor.md).
use hots_map_project::{rules::{Deed, Rule, When, Who}, *};
use std::collections::HashMap;

type P = [f64; 2];
const M: P = [128.0, 124.0];
const FULL: [i32; 2] = [256, 256];
/// All here is said in cells of the valley; the caves in the south made the map longer, and with them the valley lies so much higher.
const LIFT: f64 = 4.0;
fn at(p: P) -> At { At::of(p[0], p[1] + LIFT) }

fn far(a: P, b: P) -> f64 { (a[0] - b[0]).hypot(a[1] - b[1]) }
fn piece(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
    far(p, [a[0] + dx * t, a[1] + dy * t])
}
fn from_way(p: P, way: &[P]) -> f64 { way.windows(2).map(|w| piece(p, w[0], w[1])).fold(f64::MAX, f64::min) }
/// How a house is turned that looks from there to there: at 0 its door is on the lower side.
fn facing(from: P, to: P) -> f64 { (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees() + 90.0 }
fn over(p: P) -> P { [2.0 * M[0] - p[0], p[1]] }
fn down(p: P) -> P { [p[0], 2.0 * M[1] - p[1]] }
/// Chance by a place: always the same.
fn hash(x: i32, y: i32, salt: u32) -> f64 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    f64::from((h ^ (h >> 15)) >> 8) / f64::from(1u32 << 24)
}
fn noise(p: P, size: f64, salt: u32) -> f64 {
    let (x, y) = (p[0] / size, p[1] / size);
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - i), s(y - j));
    let h = |a: f64, b: f64| hash((i + a) as i32, (j + b) as i32, salt);
    let low = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * u;
    let top = h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * u;
    (low + (top - low) * v) * 2.0 - 1.0
}

// ---- the plan: the blue side's half; the red one is its mirror
const TOP: [P; 12] = [
    CORE, [44.0, 138.0], [44.0, 155.0], [45.0, 166.0], [48.0, 173.0], [54.0, 178.0],
    [72.0, 178.0], [81.0, 178.0], [90.0, 178.0], [108.0, 178.0], [118.0, 179.0], [128.0, 182.0],
];
const START: P = [31.5, 124.0];
const SQUARE: P = [128.0, 153.0];
/// Where the offerings lie: a clearing on either side of the lake, and two that both sides come to.
const GIFTS: [P; 4] = [CLEARING, [151.5, 89.0], [128.0, 111.0], [128.0, 76.5]];
/// The altar of the blue side; the red one's is across the lake.
const ALTAR: P = [116.5, 94.0];
const LAKE: P = [128.0, 94.0];
const CLEARING: P = [104.5, 89.0];
/// A camp of each side in either of its woods, nearest to the lane it pushes: giants above, knights below.
const SIEGE: P = [92.5, 151.0];
const KNIGHTS: P = [92.5, 97.0];
/// The axis from the north to the south: the nest, the lane, the square, the middle, the lake, the lane, the mouth of the caves.
const NEST: P = [128.0, 201.0];
const MOUTH: P = [128.0, 50.6];
/// Whoever holds it sees who goes to the square.
const TOWER: P = [104.5, 146.5];
/// The bells of the seal, off the paths behind the forts, one in every wood.
const BELLS: [P; 2] = [[68.2, 151.0], [68.2, 97.0]];
/// The quiet corner of a base.
const REST: P = [35.0, 147.0];
/// The caves of the blue side: where one comes out, the men of snow, the squires; the tunnel in the middle leads to the red side's.
const CAVE_IN: P = [94.0, 34.0];
const CAVE_SNOW: P = [73.0, 33.0];
const CAVE_HALL: P = [48.5, 32.0];
const CAVE_HEART: P = [128.0, 29.0];
/// What holds the roof up: where, how wide, which model.
const PILLARS: [(P, f64, &str, u16); 6] = [
    ([80.6, 37.6], 1.15, "IceColumn", 0), ([65.6, 27.6], 1.1, "Stalagmite", 0), ([56.6, 29.2], 1.0, "IceColumn", 1), ([41.6, 28.6], 1.0, "Stalagmite", 1), ([90.6, 29.9], 0.9, "Stalagmite", 2), ([122.6, 30.6], 1.0, "IceColumn", 0),
];
/// What lies below this is the caves'.
const DEEP: f64 = 44.0;

/// A town: its gate, where its lane goes through it, and how long the yard behind the gate is. All that belongs to it is measured from here,
/// `u` along the lane to the enemy, `n` to the left of it, so that nothing in it stands askew.
#[derive(Clone, Copy)]
struct Town { gate: P, turn: f64, long: f64 }
/// Half of a yard's width: the two walls beside a gate with its towers end there.
const HALF: f64 = 9.5;
/// The upper lane's keep and fort, the middle lane's. The lower ones are the upper ones turned over.
const TOWNS: [Town; 4] = [
    Town { gate: [72.0, 178.0], turn: 0.0, long: 18.0 },
    Town { gate: [108.0, 178.0], turn: 0.0, long: 18.0 },
    Town { gate: [72.0, 124.0], turn: 0.0, long: 18.0 },
    Town { gate: [104.0, 124.0], turn: 0.0, long: 18.0 },
];
/// How wide the round yard of a base is.
const RING: f64 = 15.0;
const CORE: P = [44.0, 124.0];
impl Town {
    fn at(&self, u: f64, n: f64) -> P { let (sin, cos) = self.turn.to_radians().sin_cos(); [self.gate[0] + u * cos - n * sin, self.gate[1] + u * sin + n * cos] }
    fn of(&self, p: P) -> P { let (sin, cos) = self.turn.to_radians().sin_cos(); let (x, y) = (p[0] - self.gate[0], p[1] - self.gate[1]); [x * cos + y * sin, y * cos - x * sin] }
    /// What stands in a yard keeps to the grid of the map.
    fn put(&self, u: f64, n: f64) -> P { self.at(u, n).map(|k| (k * 2.0).round() / 2.0) }
}
/// The blue side's upper half of what is there.
fn folded(p: P) -> P { let p = if p[0] > M[0] { over(p) } else { p }; if p[1] < M[1] { down(p) } else { p } }
/// Cells inside of the nearest town's yard, and the place in it.
fn yard(p: P) -> (f64, P) {
    TOWNS.iter().map(|town| { let at = town.of(folded(p)); ((HALF - at[1].abs()).min(-at[0]).min(at[0] + town.long), at) }).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((-99.0, [0.0; 2]))
}

// Walkability and the tracks in the snow share the same centre lines.
// The last four paths are narrower flanks, exposed at the camps. None
// crosses the live gate or ends between a tower and its wall.
const CUTS: [(&[P], f64); 8] = [
    (&[[81.0,178.0],[79.0,165.0],[76.5,151.0],[77.5,138.0],[79.0,124.0]], 3.5),
    (&[[81.0,70.0],[79.0,83.0],[76.5,97.0],[77.5,110.0],[79.0,124.0]], 3.5),
    (&[[116.0,178.0],[116.0,165.0],[111.0,153.0],[115.0,139.0],[115.0,124.0]], 3.45),
    (&[[116.0,70.0],[116.0,82.0],ALTAR,[115.0,108.0],[115.0,124.0]], 3.45),
    (&[[88.0,176.0],[88.0,166.0],SIEGE], 2.95),
    (&[[88.0,72.0],[88.0,82.0],KNIGHTS], 2.95),
    (&[[85.5,126.0],[87.0,134.0],[91.0,142.0],SIEGE], 2.85),
    (&[[85.5,122.0],[87.0,114.0],[91.0,106.0],KNIGHTS], 2.85),
];

// The short abutment under the natural rock, beyond the breakable
// wall. The stone ledge curves back, leaving both shoulders open.
fn rampart(p: P) -> bool {
    TOWNS.iter().any(|town| {
        let [u, n] = town.of(folded(p));
        (-1.6..=0.85).contains(&u) && (9.0..=11.5).contains(&n.abs())
    })
}

fn ledge(u: f64, n: f64, side: bool) -> f64 {
    let edge = if side && n > 0.0 { 14.8 } else { 12.35 };
    let p = [u, n.abs()];
    (3.15 - piece(p, [0.0, 12.0], [-4.3, edge]))
        .max(2.4 - piece(p, [-4.3, edge], [-6.4, edge+1.6]))
}

/// How far inside of the blue side's caves it is.
fn cave(p: P) -> f64 {
    let disc = |c: P, r: f64| r - far(p, c);
    let way = |way: &[P], half: f64| half - from_way(p, way);
    let is = [
        disc(CAVE_IN, 6.6), disc(CAVE_SNOW, 9.6), disc([68.0, 31.0], 8.0), disc(CAVE_HALL, 9.0), disc([53.0, 33.0], 7.4), disc(CAVE_HEART, 6.2),
        way(&[CAVE_IN, [86.0, 31.5], CAVE_SNOW], 3.3), way(&[CAVE_SNOW, [60.5, 34.5], CAVE_HALL], 3.2), way(&[CAVE_IN, [101.0, 30.5], [110.0, 27.5], [119.0, 30.5], CAVE_HEART], 3.1),
        disc([37.0, 36.5], 4.0), way(&[CAVE_HALL, [37.0, 36.5]], 2.6),
    ].into_iter().fold(f64::MIN, f64::max);
    let is = PILLARS.iter().map(|(at, r, ..)| far(p, *at) - r).fold(is, f64::min);
    (is + noise(p, 4.2, 71) * 0.95 + noise(p, 1.9, 72) * 0.3).min(p[1] - 21.0).min(p[0] - 25.5)
}

/// 1: right behind it, as the camera looks, one walks; 0: nobody does.
fn hides(p: P) -> f64 {
    let floor = |p: P| if p[1] < DEEP { cave(p) } else { 5.0 - far(p, MOUTH) };
    let near = [1.5, 3.0, 4.5, 6.0].iter().map(|up| floor([p[0], p[1] + up])).fold(f64::MIN, f64::max);
    ((near + 1.6) / 2.4).clamp(0.0, 1.0)
}

struct Plan { top: Vec<P>, bottom: Vec<P>, mid: Vec<P> }
impl Plan {
    fn new() -> Self {
        let half = TOP.to_vec();
        let mut top = half.clone();
        top.extend(half[..11].iter().rev().map(|p| over(*p)));
        let bottom = top.iter().map(|p| down(*p)).collect();
        let half = [[44.0, 124.0], [56.0, 124.0], [66.0, 124.0], [72.0, 124.0], [80.0, 124.0], [86.0, 124.0], [104.0, 124.0], [118.0, 124.0]];
        let mut mid = half.to_vec();
        mid.push([128.0, 124.0]);
        mid.extend(half.iter().rev().map(|p| over(*p)));
        Self { top, bottom, mid }
    }
    /// Cells from the nearest edge of what one can walk on, inside of it above nothing. Both halves are asked as the blue one.
    fn open(&self, p: P) -> f64 { if p[1] < DEEP { cave(if p[0] > M[0] { over(p) } else { p }) } else { self.valley(p) } }
    fn valley(&self, p: P) -> f64 {
        let p = if p[0] > M[0] { over(p) } else { p };
        let disc = |c: P, r: f64| r - far(p, c);
        let egg = |c: P, a: f64, b: f64| (1.0 - ((p[0] - c[0]) / a).hypot((p[1] - c[1]) / b)) * a.min(b);
        let way = |way: &[P], half: f64| half - from_way(p, way);
        let all = [
            way(&self.top, 7.6), way(&self.bottom, 7.6), way(&self.mid, 7.8),
            // the bases and what is around their towns
            disc(CORE, RING),
            disc(REST, 7.5), way(&[[38.0, 136.0], REST], 4.0),
            // The western cut and the exposed eastern cut give two ways to
            // rotate between lanes. Neither goes through a town's flank.
            CUTS.iter().map(|(path, width)| way(path, *width)).fold(f64::MIN, f64::max),
            // the middle of the lanes, where the sides meet
            disc([128.0, 182.0], 8.8), disc([128.0, 66.0], 8.8), disc([128.0, 124.0], 9.5),
            // the north: the square and the giants' camp, the tower between them
            disc(SQUARE, 16.5), disc(SIEGE, 7.4), disc(TOWER, 4.4),
            way(&[[128.0, 131.0], [128.0, 175.0]], 4.6), way(&[SIEGE, [101.0, 152.5], [114.0, 153.0]], 3.3),
            way(&[SIEGE, [83.0, 154.0], [76.5, 151.0]], 3.0), way(&[[104.0, 153.0], [108.0, 162.0], [117.5, 168.0], [120.0, 176.0]], 3.1), way(&[TOWER, [109.0, 142.0], [114.0, 136.0], [118.0, 128.0]], 3.1),
            // the south: the lake and the knights' camp, the clearing of the offerings
            egg(LAKE, 17.5, 14.5), disc(KNIGHTS, 7.4), disc(CLEARING, 5.0),
            way(&[[128.0, 118.0], [128.0, 73.0]], 4.6), way(&[KNIGHTS, [102.0, 96.0], [114.0, 94.0]], 3.3),
            way(&[KNIGHTS, [83.0, 94.0], [76.5, 97.0]], 3.0), way(&[[100.0, 95.0], CLEARING, [112.0, 84.5], [118.0, 78.5], [120.0, 72.0]], 3.1), way(&[[103.0, 96.5], [109.0, 105.0], [114.0, 112.0], [118.0, 120.0]], 3.1),
            // where the bells hang
            way(&[[76.5, 151.0], BELLS[0]], 2.3), disc(BELLS[0], 3.4), way(&[[76.5, 97.0], BELLS[1]], 2.3), disc(BELLS[1], 3.4),
            // the nest over the upper lane with a way on each side, the hollow with the mouth of the caves under the lower one
            disc(NEST, 8.0), way(&[[115.5, 184.0], [117.0, 191.0], [119.5, 196.5], [124.5, 200.0]], 3.3),
            disc(MOUTH, 5.4), way(&[[114.5, 62.0], [117.0, 53.5], [123.0, 50.5]], 3.0),
        ];
        let is = all.into_iter().fold(f64::MIN, f64::max);
        // Rounded shelves for hall and well, a narrower apron to the gate.
        // Cliffs are subtracted after the trails, so the end of each wall
        // is anchored even where a path joins the lane.
        let q = folded(p);
        let mut is = is;
        for town in &TOWNS {
            let [u,n] = town.of(q);
            if u.abs() > 25.0 || n.abs() > 23.0 { continue }
            let pad = 5.05 - (u + 11.0).hypot(n.abs() - 5.5);
            let throat = 8.95 - piece([u,n], [0.0,0.0], [-10.0,0.0]);
            is = is.max(pad).max(throat);
            is = is.min(-ledge(u,n,town.gate[1] > M[1]));
        }
        let rough = ((far(p, CORE) - RING - 1.0) / 3.0).clamp(0.0, 1.0);
        // the map's own edge, and a rim that is no straight line
        let edge = (p[0] - 25.5).min(226.0 - p[1]);
        (is + noise(p, 5.0, 7) * 0.7 * rough).min(edge)
    }
    /// Where a house has its back in the woods and its door at the clearing: so far from its middle, deepest in what is shut.
    fn nook(&self, middle: P, r: f64) -> P {
        (0..48).map(|k| { let (sin, cos) = (f64::from(k) * 7.5).to_radians().sin_cos(); [middle[0] + r * cos, middle[1] + r * sin] })
            .min_by(|a, b| { let deep = |p: P| [[0.0, 0.0], [2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]].iter().map(|[x, y]| self.open([p[0] + x, p[1] + y])).fold(f64::MIN, f64::max); deep(*a).total_cmp(&deep(*b)) }).unwrap_or(middle)
    }
    fn lanes(&self, p: P) -> f64 { [&self.top, &self.mid, &self.bottom].into_iter().map(|way| from_way(p, way)).fold(f64::MAX, f64::min) }
}

/// The name of what stands on the other side: a gate and a wall lie in one direction, and it is a part of their names.
fn mirrored(name: &str, is_down: bool) -> String {
    if let Some(k) = name.find("Radial") {
        let rest = &name[k + 6..];
        let many = rest.bytes().take_while(u8::is_ascii_digit).count();
        let at: i32 = rest[..many].parse().unwrap_or(0);
        // twenty-four of them stand around a ring, none on an axis of it
        return format!("{}Radial{}{}", &name[..k], (if is_down { 11 - at } else { 23 - at }).rem_euclid(24), &rest[many..]);
    }
    let swap = |name: String, a: &str, b: &str| name.replace(a, "\0").replace(b, a).replace('\0', b);
    let mut name = swap(name.to_owned(), "BRUL", "BLUR");
    let (side, kept) = name.strip_suffix("VisionBlocked").map_or((String::new(), name.clone()), |head| {
        let line = ["Vertical", "BLUR", "BRUL"].iter().filter_map(|line| head.find(line).map(|k| k + line.len())).max().unwrap_or(head.len());
        (head[line..].to_owned(), head[..line].to_owned())
    });
    let side = match (side.as_str(), is_down) {
        ("Left", false) => "Right", ("Right", false) => "Left",
        ("TL", false) => "TR", ("TR", false) => "TL", ("BL", false) => "BR", ("BR", false) => "BL",
        ("TL", true) => "BL", ("BL", true) => "TL", ("TR", true) => "BR", ("BR", true) => "TR",
        (same, _) => same,
    }.to_owned();
    if name.ends_with("VisionBlocked") { name = format!("{kept}{side}VisionBlocked") }
    name
}

struct Work { project: Project, kinds: Kinds, all: Vec<Thing>, sizes: HashMap<(String, u16), [[f64; 3]; 2]>, taken: Vec<(P, f64)> }
impl Work {
    fn decor(&mut self, name: &str, variation: u16, at: P, model: f64, scale: f64, height: f64, solid: Option<bool>) {
        let decor = Decor { name: name.to_owned(), variation, scale: Fixed::of(scale), height: Fixed::of(height), solid };
        // a decoration looks a quarter of a turn to the right of where it is said to stand
        self.all.push(Thing::decor(decor, At::of(at[0], at[1]), Angle::of(model - 90.0)));
    }
    fn both(&mut self, name: &str, variation: u16, at: P, model: f64, scale: f64, height: f64, solid: Option<bool>) {
        self.decor(name, variation, at, model, scale, height, solid);
        if (at[0] - M[0]).abs() > 0.05 { self.decor(name, variation, over(at), 180.0 - model, scale, height, solid) }
    }
    /// A building of the blue side and its brother of the red one.
    fn building(&mut self, name: &str, at: P) {
        // The same radial mesh is canted by half a 15° sector on both teams.
        let (blue, red) = if name.starts_with("TownWallRadial") { (262.5, 82.5) } else { (0.0, 180.0) };
        self.all.push(Thing::unit(name, 11, At::of(at[0], at[1]), Angle::of(blue)));
        let at = over(at);
        self.all.push(Thing::unit(&mirrored(name, false), 12, At::of(at[0], at[1]), Angle::of(red)));
    }
    fn four(&mut self, name: &str, at: P) {
        self.building(name, at);
        self.building(&mirrored(name, true), down(at));
    }
    fn unit(&mut self, name: &str, player: u8, at: P, facing: f64) { self.all.push(Thing::unit(name, player, At::of(at[0], at[1]), Angle::of(facing))) }
    fn camp(&mut self, kind: CampKind, at: P, facing: f64) {
        self.all.push(Thing::camp(Camp::new(kind), At::of(at[0], at[1]), Angle::of(facing)));
        if (at[0] - M[0]).abs() > 0.05 { self.all.push(Thing::camp(Camp::new(kind), At::of(over(at)[0], at[1]), Angle::of(180.0 - facing))) }
    }
    /// The rectangle a decoration takes when it is turned so: from its middle to a corner, and from its own place to that middle.
    fn body(&self, name: &str, variation: u16, model: f64, scale: f64) -> Option<(P, P)> {
        let [low, top] = *self.sizes.get(&(name.to_owned(), variation))?;
        let (half, mid) = ([0, 1].map(|k| (top[k] - low[k]) / 2.0 * scale), [0, 1].map(|k| (top[k] + low[k]) / 2.0 * scale));
        let (sin, cos) = model.to_radians().sin_cos();
        let turned = [half[0] * cos.abs() + half[1] * sin.abs(), half[0] * sin.abs() + half[1] * cos.abs()];
        Some((turned, [mid[0] * cos - mid[1] * sin, mid[0] * sin + mid[1] * cos]))
    }
    /// Its middle there, not its own place; and on the other side the same turned back.
    fn block(&mut self, name: &str, variation: u16, middle: P, model: f64, scale: f64) {
        for (middle, model) in [(middle, model), (over(middle), 180.0 - model)] {
            if let Some((_, off)) = self.body(name, variation, model, scale) {
                self.decor(name, variation, [middle[0] - off[0], middle[1] - off[1]], model, scale, 0.0, Some(false));
            }
        }
    }
}

const OURS: &str = "Storm_Doodad_FrostCrown_";
const JUNGLE: &str = "Storm_Doodad_WCAV_Jungle_";
const OUTER: &str = "Storm_Doodad_WCAV_JungleOuter_";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(&args[0])?)?;
    let mut sizes = HashMap::new();
    for entry in index["entries"].as_array().ok_or("entries")? {
        for one in entry["variants"].as_array().into_iter().flatten() {
            let of = |k: usize, n: usize| one["bounds"][k][n].as_f64().unwrap_or(0.0);
            sizes.insert((entry["name"].as_str().unwrap_or("").to_owned(), one["number"].as_u64().unwrap_or(0) as u16), [0, 1].map(|k| [0, 1, 2].map(|n| of(k, n))));
        }
    }
    let plan = Plan::new();
    let mut own = Own::new([208, 208], "StormKingsCrestWinterRavenCourt", 5, 5);
    own.cores = [at(CORE), at(over(CORE))];
    own.starts = [START, over(START)].map(at);
    let mut project = Project::new("Новогодняя долина — Ледяная корона", &own.slug(), own.middle());
    assert_eq!((own.whole(), own.middle()), (FULL, at(M)));
    project.own = Some(own);
    project.symmetry = Symmetry::None;
    project.light = std::env::var("LIGHT").unwrap_or_else(|_| "StormRavenCourtFinal".to_owned());
    project.fog = true;
    project.day = Some(Day { day: Fixed::of(150.0), long: Fixed::of(75.0), dusk: Fixed::of(10.0), night: "StormTransylvania".to_owned() });
    // cobbles, snowy flagstones, ice, broken stone, a trodden road, snow, drifts, frozen earth
    for (k, name) in ["storm_winterravencourt_1", "storm_alterac_9", "storm_alterac_7", "storm_alterac_4", "storm_alterac_3", "storm_alterac_5", "storm_alterac_6", "storm_alterac_1"].into_iter().enumerate() {
        project.swap(k as u8, Some(name), "Зимние текстуры");
    }

    // ---- the lanes
    for (way, is_side) in [(&plan.top, true), (&plan.mid, false), (&plan.bottom, true)] {
        project.new_line(Line {
            points: way.iter().map(|p| at(*p)).collect(), width: Fixed::of(if is_side { 4.6 } else { 5.0 }), soft: Fixed::of(1.6), rough: Fixed::of(0.9), texture: String::new(), is_lane: true, ..Line::new(Course::Road)
        });
    }

    // ---- the ground: woods stand higher, the lake lies lower
    let below = |x: i32, y: i32| ((0..=FULL[0]).contains(&x) && (0..=FULL[1]).contains(&y)).then_some(8 * PARTS);
    let ice = |p: P| (1.0 - ((p[0] - LAKE[0]) / 12.5).hypot((p[1] - LAKE[1]) / 9.5)) * 9.5 + noise(p, 4.0, 21) * 0.8;
    let mut stroke = Stroke::new(project.relief());
    for y in 0..=FULL[1] {
        for x in 0..=FULL[0] {
            let p = [f64::from(x), f64::from(y) - LIFT];
            let q = if p[0] > M[0] { over(p) } else { p };
            let open = plan.valley(p);
            let s = |t: f64| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            // Two shelves of granite with wind-cut channels. Walkable rims
            // and the live wall bases stay level; only the bank behind rises.
            let d = -open + noise(q, 4.7, 17) * 0.52;
            let erosion = (noise(q, 6.2, 15).abs() * 1.6).min(1.0);
            let wood = s((d - 0.15) / 2.8) * (1.28 + 0.53 * erosion)
                + s((d - 2.0) / 2.5) * (1.65 + 1.2 * noise(q, 8.0, 3))
                + s((d - 5.0) / 4.0) * (1.7 + 1.2 * erosion + noise(q, 5.0, 4) * 0.54);
            // the woods of the camps lie in hollows under the lanes, the camps themselves on their shelves
            let gorge = (1.0 - s((far(q, SIEGE) - 8.0) / 25.0)).max(1.0 - s((far(q, KNIGHTS) - 8.0) / 25.0));
            let trench = -1.42 * gorge * s((plan.lanes(q)-6.0)/10.0)
                * s((far(q, LAKE)-11.0)/6.0) * s((open+2.0)/4.3);
            let shelf = 0.95 * (1.0 - s((far(q, SIEGE) - 5.2) / 4.6)).max(1.0 - s((far(q, KNIGHTS) - 5.2) / 4.6))
                // the hill of the core, the nest up on its rock, the hollow at the mouth of the caves
                + 0.90 * (1.0 - s((far(q, CORE) - RING - 1.0) / 6.5)).max(1.0 - s((far(q, START) - 8.0) / 7.0))
                + 1.65 * (1.0 - s((far(q, NEST) - 6.4) / 6.0)) - 1.15 * (1.0 - s((far(q, MOUTH) - 5.0) / 6.5))
                + 0.42 * (1.0 - s((far(q, SQUARE) - 13.6) / 2.6)) + 0.6 * (1.0 - s((far(q, TOWER) - 2.6) / 3.2));
            let field = s((open - 1.0) / 3.0) * s((plan.lanes(p) - 3.5) / 4.0) * noise(q, 9.0, 5) * 0.16 * s(-yard(p).0 / 3.0) * s((far(q, CORE) - RING) / 3.0);
            let lake = -0.72 * s((ice(q) + 1.4) / 2.6);
            let above = 8.0 + wood + trench + shelf * s((open + 1.6) / 2.2) + if lake < -0.01 { lake } else { field };
            // Below, the walls go straight up from an uneven floor into the rock of the hills between.
            let to = if p[1] < DEEP + 6.0 {
                let (hole, d) = (cave(q), -cave(q) + noise(q, 4.7, 17) * 0.52);
                // level where they train; the wall on the camera's side is low, or it would hide the floor behind it
                let level = s((far(q, CAVE_SNOW) - 8.0) / 2.5) * s((far(q, CAVE_HALL) - 7.5) / 2.5);
                let walls = s((d + 0.4) / 1.7) * (3.2 + noise(q, 3.4, 74) * 1.1) + s((d - 1.6) / 3.4) * (1.9 + noise(q, 5.5, 75) * 1.5) + s((d - 4.0) / 5.0) * (1.2 + noise(q, 8.0, 78) * 1.8);
                let below = 7.0 + 0.42 * noise(q, 6.0, 73) * s(hole / 2.5) * level + walls * (1.0 - 0.66 * hides(q));
                let t = s((p[1] - DEEP + 5.0 + noise(q, 6.5, 79) * 1.6) / 6.5);
                below + (above - below) * t
            } else { above };
            let to = (to * f64::from(PARTS)).round() as i32;
            if to != 8 * PARTS {
                project.dab(&mut stroke, Brush { does: Does::Level { to, by: 256 }, radius: 2048, soft: 0 }, at(p), &below);
            }
            if x < FULL[0] && y < FULL[1] {
                let middle = [p[0] + 0.5, p[1] + 0.5];
                // Match the footprint of both end piers and the full wall.
                // Keep the destructible front clear of permanent blockers.
                if plan.open(middle) < 0.0 || rampart(middle) {
                    project.dab(&mut stroke, Brush { does: Does::Pass(Pass::Shut), radius: 2048, soft: 0 }, at(middle), &below);
                }
            }
        }
    }
    project.stroked(stroke, "Рельеф и границы");

    // Each texel gets one mixture. A Trace of overlapping single-material
    // dabs keeps only the strongest dab and leaves circles and hard seams.
    let trace = Trace::new(project.paint());
    let smooth = |a: f64, b: f64, v: f64| {
        let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let surface = |p: P| {
        let p = [p[0], p[1] - LIFT];
        let q = if p[0] > M[0] { over(p) } else { p };
        let drift = noise(q, 4.7, 31) + noise(q, 1.85, 32) * 0.44;
        let grain = noise(q, 0.91, 33) * 0.36 + noise(q, 0.46, 34) * 0.16;
        let wear = noise(q, 3.2, 41) * 0.68 + noise(q, 8.0, 42) * 0.42;
        let edge = drift * 0.72 + grain;
        let mut weights = [0.0f32; 8];
        weights[5] = 1.0;
        let mut coat = |layer: usize, amount: f64| {
            let a = amount.clamp(0.0, 1.0) as f32;
            for w in &mut weights { *w *= 1.0 - a; }
            weights[layer] += a;
        };
        // Wind-carved snow, more pronounced between the trees.
        let deep = 1.0 - smooth(DEEP - 5.0, DEEP + 1.2, q[1] + edge * 1.5);
        let open = if deep > 0.5 { cave(q) } else { plan.valley(q) };
        coat(6, 0.12 + 0.66 * smooth(-0.74, 0.86, drift + grain - open.clamp(-2.0, 3.0) * 0.18));
        coat(3, smooth(0.65, 2.5, -open + edge) * (1.0-smooth(2.4,4.0,-open + grain))*0.66);
        let way = plan.lanes(q);
        // Light snow paths make the rotations legible beside the paved lanes.
        let route = CUTS.iter().map(|(path, _)| from_way(q, path)).fold(f64::MAX, f64::min);
        coat(3, (1.0 - smooth(0.85, 3.6, route + edge)) * 0.34 * smooth(0.1, 2.2, open));
        let road = 1.0 - smooth(1.25, 4.95, way + wear + grain);
        coat(4, road * (0.53 + 0.13 * wear));
        coat(3, road * (0.25 + 0.19 * noise(q, 3.4, 43)));
        coat(5, road * smooth(0.08, 0.86, drift + grain) * 0.51);

        let camp = [KNIGHTS, SIEGE, CLEARING, NEST, MOUTH].into_iter().map(|c| far(q, c)).fold(f64::MAX, f64::min);
        coat(3, (1.0 - smooth(2.4, 6.7, camp + edge)) * 0.69);
        let stones = (5.5 - far(q, REST)).max(3.2 - far(q, TOWER)).max(1.8 - far(q, BELLS[0])).max(1.8 - far(q, BELLS[1]));
        coat(1, smooth(-1.6, 1.55, stones + edge) * 0.87);

        let lake = ice(q);
        coat(2, smooth(-1.8, 1.15, lake + grain));
        coat(5, (1.0 - smooth(0.0, 2.3, (lake + edge).abs())) * 0.42);
        let circle = far(q, SQUARE);
        let plaza = (13.2 - circle).max((3.6 - (q[0] - 128.0).abs()).min((q[1] - 131.0).min(175.0 - q[1])));
        let square = smooth(-1.5, 1.5, plaza + edge);
        coat(1, square * 0.90);
        coat(0, smooth(3.7, 5.3, circle + edge) * (1.0 - smooth(8.7, 10.1, circle + edge)) * 0.92);
        coat(6, 1.0 - smooth(2.7, 5.5, circle + edge));
        coat(5, square * smooth(0.0, 1.05, drift + grain) * 0.47);

        // A strip of cobbles runs out through the gate and feathers into
        // the road. Snow settles on the sheltered sides, clear of the street.
        let (inside, [u, n]) = yard(q);
        let wall = HALF - n.abs();
        let court = smooth(-2.0, 2.5, (8.5 - piece([u,n],[-10.5,0.0],[-1.0,0.0])).min(inside + 1.7) + edge*1.35);
        let street = 1.0 - smooth(1.58, 3.55, n.abs() + edge * 0.55);
        let apron = smooth(-6.75, 2.0, inside + 1.15 * edge);
        let pad = (u + 11.0).hypot(n.abs() - 5.5);
        coat(1, court * 0.63);
        coat(0, street * apron * 0.72);
        coat(0, (1.0 - smooth(2.0, 4.0, pad + edge * 0.35)) * 0.77);
        coat(5, court * (0.13 + 0.58 * smooth(-0.27, 0.88, drift + grain)) * (1.0 - street * 0.68));
        coat(6, court * (1.0 - smooth(0.3, 3.1, wall + edge)) * 0.82);
        let core = far(q, CORE);
        let base = 1.0 - smooth(RING - 1.9, RING + 1.45, core + edge);
        let spoke = smooth(7.5, 10.0, core) * (1.0 - smooth(1.85, 3.45, way + edge * 0.5));
        let inlay = 1.0 - smooth(0.52, 1.33, (core - 10.0).abs());
        coat(1, base * 0.96);
        coat(0, base * 0.9 * spoke.max(inlay));
        coat(5, base * (0.08 + 0.38 * smooth(0.05, 0.92, drift + grain)));
        if deep > 0.0 {
            // No snow falls there: frozen earth, scree at the walls, ice where water stood, flagstones where they train.
            let (below, open) = (deep, cave(q));
            coat(7, below);
            coat(3, below * (0.30 + 0.62 * smooth(2.1, -0.4, open + edge * 0.8)));
            // rime on the ledges, veins of ice through the rock
            coat(6, below * smooth(-0.8, -2.4, open) * smooth(-0.1, 0.7, noise(q, 3.1, 80) + grain) * 0.55);
            coat(2, below * smooth(-0.6, -1.6, open) * smooth(0.16, 0.02, noise(q, 7.0, 81).abs()) * 0.7);
            let pool = noise(q, 5.2, 76) + 0.35 * noise(q, 2.0, 77);
            coat(2, below * smooth(0.12, 0.42, pool) * smooth(0.0, 1.6, open) * 0.92);
            let ring = (far(q, CAVE_SNOW) - 6.4).min(far(q, CAVE_HALL) - 6.6);
            coat(1, below * smooth(1.6, -0.6, ring + edge * 0.7) * 0.82);
            coat(0, below * (1.0 - smooth(0.5, 1.3, (ring + 0.2).abs())) * 0.8);
            coat(5, below * smooth(0.55, 1.0, drift + grain) * 0.30);
        }
        weights
    };
    for y in 0..FULL[1] / BLOCK {
        for x in 0..FULL[0] / BLOCK {
            project.paint_block([x, y], surface);
        }
    }
    project.drawn(trace, "Снег, лёд и мостовая");

    let mut w = Work { project, kinds: Kinds::default(), all: Vec::new(), sizes, taken: Vec::new() };
    w.towns();
    w.camps();
    w.caves();
    w.nest();
    w.square();
    w.lake();
    w.bases(&plan);
    w.woods(&plan);
    w.bushes(&plan);

    let (things, kinds) = (std::mem::take(&mut w.all), std::mem::take(&mut w.kinds));
    let things: Vec<Thing> = things.into_iter().map(|mut thing| { thing.at = thing.at.plus(At::of(0.0, LIFT)); thing }).collect();
    println!("{} things", things.len());
    w.project.put(&kinds, things);
    w.rules();
    w.project.symmetry = Symmetry::LeftRight;
    w.film();
    w.project.script = std::fs::read_to_string("tools/frostcrown/map.galaxy")?;
    let folder = std::path::Path::new(&args[1]);
    std::fs::create_dir_all(folder)?;
    w.project.save(folder).map_err(|why| format!("{why:?}"))?;
    println!("towns {}, lanes {}", w.project.towns().len(), w.project.lanes().len());
    for town in w.project.towns() { println!("  {} lane {} last {} parts {}", town.player, town.lane, town.is_last, town.buildings.len()) }
    // from above, a byte for a cell: how far from the edge it is
    if let Some(file) = args.get(2) {
        let all: Vec<u8> = (0..FULL[1]).rev().flat_map(|y| (0..FULL[0]).map(move |x| [f64::from(x) + 0.5, f64::from(y) + 0.5 - LIFT])).map(|p| (128.0 + plan.open(p) * 6.0).clamp(0.0, 255.0) as u8).collect();
        std::fs::write(file, [format!("P5 {} {} 255\n", FULL[0], FULL[1]).into_bytes(), all].concat())?;
    }
    // what stands where no one could stand
    for (_, thing) in w.project.things().filter(|one| one.1.is_unit()) {
        let p = thing.at.real();
        let open = plan.open([p[0], p[1] - LIFT]);
        if open < 1.0 && !thing.what.name().contains("Wall") { println!("  {} at {:?} is {open:.1} from the edge", thing.what.name(), thing.at.real()) }
    }
    Ok(())
}

impl Work {
    /// Every town by one measure: the gate across the lane, a tower and a wall on each side of it; in the yard behind, the hall to the left of the street
    /// and the well to the right, one across from the other; the live wall ends in the cliff on either side.
    fn towns(&mut self) {
        // The defensive front is always normal to the lane. The game places
        // the gate along Y. Radial stone meshes use the model's -Y facing.
        for (k, town) in TOWNS.iter().enumerate() {
            let level = if k % 2 == 0 { "L3" } else { "L2" };
            let side_lane = k < 2;
            let unit = |name: String, u, n| (name, town.put(u, n));
            let mut pieces = vec![
                unit(format!("TownGate{level}VerticalLeftVisionBlocked"), 0.0, 0.0),
                unit(format!("TownTownHall{level}"), -11.0, 5.5),
                unit(format!("TownMoonwell{level}"), -11.0, -5.5),
            ];
            for sign in [-1.0, 1.0] {
                pieces.push(unit(format!("TownCannonTower{level}"), 0.0, sign * 4.0));
                let wall = if sign > 0.0 { 5 } else { 6 };
                pieces.push(unit(format!("TownWallRadial{wall}{level}"), -0.5, sign * 7.0));
            }
            for (name, at) in pieces {
                if side_lane { self.four(&name, at) } else { self.building(&name, at) }
            }
            let mut trim = |name: &str, variation: u16, u: f64, n: f64, turn: f64, height: f64, scale: f64| {
                let at = town.at(u, n);
                self.both(name, variation, at, turn, scale, height, Some(false));
                if side_lane { self.both(name, variation, down(at), -turn, scale, height, Some(false)) }
            };
            // A low stop at each end of the gate. Short staggered steps
            // lead to the buildings; the remaining edges are snow and rock.
            for sign in [-1.0, 1.0] {
                trim("Storm_Doodad_KingsCrest_RavenCourt_WatchTowerPillar", 0, -0.46, sign*9.68, 90.0, -0.24, 0.69);
                trim("LightOmniOrangeLarge", 0, -0.61, sign*9.1, 0.0, 2.2, 0.58);
                for (i,u) in [-3.1,-10.9].into_iter().enumerate() {
                    trim("Storm_Doodad_WinterCrest_Curb_Slabs_Snow", 4+i as u16, u, sign*2.99, 0.0, 0.02, 0.94);
                }
            }
            // Irregular buttresses buried in the ridge, then firs at
            // staggered heights. Vary the silhouette between the lanes.
            for side in [1.0, -1.0] {
                let edge = if side_lane && side > 0.0 { 14.8 } else { 12.35 };
                let h = if side_lane { 1.0 } else { 0.87 };
                let j = if k % 2 == 0 { 0.0 } else { 0.77 };
                for (suffix, u, n, turn, scale) in [
                    ("AD", -0.21, 11.68, 12.0, 0.75),
                    ("AN", -3.72, edge, 17.0, 0.85),
                    ("Q", -6.68, edge+1.17, 47.0, 0.55),
                    ("J", -10.6-j, 13.95+j, 8.0, 0.66),
                    ("AJ", -1.9, 15.55+j, 38.0, 0.69),
                ] {
                    let p = town.at(u, side*n);
                    let who = format!("{JUNGLE}{suffix}");
                    self.block(&who, 0, p, turn*side, scale);
                    self.taken.push((p, 1.75));
                    if side_lane {
                        self.block(&who, 0, down(p), -turn*side, scale);
                        self.taken.push((down(p), 1.75));
                    }
                }
                for (i,(u,n,scale)) in [(-2.2,edge+0.9,0.72),(-5.4,edge+2.25,1.02),(-9.45,14.2+j,0.76),(-13.1,13.13+j,0.64)].into_iter().enumerate() {
                    let p = town.at(u,side*n);
                    let a = 38.0+79.0*i as f64;
                    let tree = "Storm_Doodad_WCAV_SnowTree";
                    self.both(tree, ((i+k)%3) as u16, p,a,scale*h,-0.28,Some(false));
                    self.taken.push((p,1.32));
                    if side_lane {
                        self.both(tree, ((i+k+1)%3) as u16,down(p),-a,scale*h,-0.28,Some(false));
                        self.taken.push((down(p),1.32));
                    }
                }
                for (i,(u,n)) in [(-2.3,9.16),(-4.3,9.65),(-7.3,10.06),(-12.2,10.45),(-14.65,8.94)].into_iter().enumerate() {
                    let p=town.at(u,side*n);
                    let plant = "Storm_Doodad_WCAV_Foliage";
                    let a = 42.0 + 51.0*i as f64;
                    self.both(plant,((i+k)%7) as u16,p,a,1.05,0.0,Some(false));
                    if side_lane { self.both(plant,((i+k)%7) as u16,down(p),-a,1.05,0.0,Some(false)) }
                }
            }
        }
    }
    /// A thing of the set this map has for its own (tools/frostcrown/decor.py).
    fn ours(&mut self, name: &str, variation: u16, at: P, model: f64, scale: f64) { self.both(&format!("{OURS}{name}"), variation, at, model, scale, 0.0, Some(false)) }
    fn glow(&mut self, name: &str, at: P, scale: f64, height: f64) { self.both(name, 0, at, 0.0, scale, height, Some(false)) }
    fn camps(&mut self) {
        self.camp(CampKind::Siege, SIEGE, 270.0);
        self.camp(CampKind::Knights, KNIGHTS, 90.0);
        // the tree of the square is the boss of the map: a map to try things on, he is there at once
        self.camp(CampKind::Ent, SQUARE, 270.0);
        if let Some(What::Camp(camp)) = self.all.iter_mut().rev().find(|thing| thing.is_camp()).map(|thing| &mut thing.what) { camp.first = Fixed::of(5.0) }
        // who lives there: a tent at the clearing's edge, its door to the fire, and what they have brought with them
        let plan = Plan::new();
        for (camp, sign, tent) in [(SIEGE, 1.0, 0), (KNIGHTS, -1.0, 1)] {
            let on = |x: f64, y: f64| [camp[0] + x, camp[1] + sign * y];
            let nook = plan.nook(camp, 9.0);
            self.ours("Tent", tent, nook, facing(nook, camp), 1.15);
            self.taken.push((nook, 2.6));
            self.taken.push((camp, 6.6));
            let fire = on(-4.6, 3.6);
            self.both("Storm_Doodad_KingsCrest_Campfire", 0, fire, 0.0, 0.9, 0.0, Some(false));
            self.glow("LightOmniOrangeLarge", fire, 1.0, 1.0);
            for (name, variation, at, scale) in [("Standard", 0, on(5.0, 4.4), 1.0), ("Standard", 0, on(-5.8, 0.6), 0.9), ("Rack", 0, on(1.0, 6.3), 1.0), ("Crates", 0, on(-2.0, 6.2), 0.95)] { self.ours(name, variation, at, facing(at, camp), scale) }
            if tent == 0 { self.ours("Sled", 0, on(4.0, -5.8), 24.0, 1.0) } else { self.ours("Crag", 1, on(5.6, -4.6), 30.0, 0.7) }
        }
        // the bells nobody speaks of
        for bell in BELLS {
            let at = [bell[0], bell[1] + 0.8];
            self.unit("FrostBell", 0, at, 270.0);
            self.unit("FrostBell", 0, over(at), 270.0);
            for (k, (x, y)) in [(-2.7, 1.2), (-1.9, 2.5), (1.9, 2.5)].into_iter().enumerate() { self.both("Storm_Doodad_Heaven_CrystalPatch", 4 + k as u16, [at[0] + x, at[1] + y], 0.0, 1.0, 0.0, Some(false)) }
            self.glow("LightOmniCyan", [at[0], at[1] - 0.6], 1.0, 1.6);
            self.taken.push((bell, 3.2));
        }
        for at in [TOWER, over(TOWER)] { self.unit("XelNagaWatchTower", 0, at, 270.0) }
    }
    /// The camp that is no game's: young drakonids keep an old one in the ice, and who beats them rides it (map.galaxy).
    fn nest(&mut self) {
        let camp = [NEST[0], NEST[1] - 2.0];
        let guard = |unit: &str, x: f64, y: f64| Guard { unit: unit.to_owned(), at: At::of(x, y), facing: Angle::default() };
        self.all.push(Thing::camp(Camp { guards: Some(vec![guard("FrostWhelp", -2.3, 0.4), guard("FrostWhelp", 2.3, 0.4), guard("MercDefenderRangedMage", 0.0, 1.6)]), mercs: Some(Vec::new()), first: Fixed::of(30.0), again: Fixed::of(180.0), ..Camp::new(CampKind::Knights) }, At::of(camp[0], camp[1]), Angle::of(270.0)));
        self.unit("VehicleDragon", 0, [NEST[0], NEST[1] + 3.4], 270.0);
        if let Some(thing) = self.all.last_mut() { thing.role = Some(Role::Machine(Machine { shut: true, ..Machine::default() })) }
        self.decor(&format!("{OURS}DrakeNest"), 0, [NEST[0], NEST[1] + 3.8], 0.0, 1.25, 0.0, Some(false));
        self.decor(&format!("{OURS}DragonBones"), 0, [NEST[0] - 8.6, NEST[1] + 4.4], 32.0, 1.0, 0.0, Some(false));
        self.decor(&format!("{OURS}IceFall"), 0, [NEST[0] + 7.8, NEST[1] + 4.6], -28.0, 1.1, 0.0, Some(false));
        self.ours("Statue", 0, [NEST[0] - 9.6, NEST[1] - 5.4], 20.0, 0.9);
        for (k, (x, y, scale)) in [(-4.6, 6.4, 0.95), (-6.4, 3.0, 0.6), (-7.4, -2.0, 0.5)].into_iter().enumerate() { self.both("Storm_Doodad_Heaven_CrystalPatch", k as u16, [NEST[0] + x, NEST[1] + y], 40.0 * k as f64, scale, 0.0, Some(false)) }
        self.glow("LightOmniCyan", [NEST[0] - 3.2, NEST[1] + 4.0], 1.5, 1.4);
        self.taken.push((NEST, 9.5));
    }
    /// The mouth under its seal, and what is below: a cave for either side, a tunnel between them.
    fn caves(&mut self) {
        let mouth = [MOUTH[0], MOUTH[1] + 4.0];
        self.unit("FrostGate", 0, mouth, 270.0);
        self.unit("FrostSeal", 0, mouth, 270.0);
        self.taken.push((mouth, 5.0));
        self.ours("Statue", 0, [MOUTH[0] - 4.6, MOUTH[1] + 1.6], 24.0, 0.8);
        for (k, (x, y, scale)) in [(-5.4, -1.8, 0.6), (-3.2, -4.6, 0.45)].into_iter().enumerate() { self.both("Storm_Doodad_Heaven_CrystalPatch", 1 + k as u16, [MOUTH[0] + x, MOUTH[1] + y], 60.0, scale, 0.0, Some(false)) }
        self.glow("LightOmniCyan", [MOUTH[0], MOUTH[1] + 1.8], 1.5, 1.5);
        // out of the same stone, one for each side
        let gate = [CAVE_IN[0], CAVE_IN[1] + 4.6];
        for at in [gate, over(gate)] { self.unit("FrostGate", 0, at, 270.0) }
        self.glow("LightOmniCyan", [gate[0], gate[1] - 2.2], 1.6, 1.4);
        // the men of snow: a ring and a heap in the middle of it, so that a blow takes many
        self.ours("CaveRing", 0, CAVE_SNOW, 0.0, 1.25);
        for k in 0..12 {
            let (r, turn) = if k < 8 { (5.4, f64::from(k) * 45.0 + 22.5) } else { (1.9, f64::from(k) * 90.0 + 45.0) };
            let (sin, cos) = f64::to_radians(turn).sin_cos();
            let at = [CAVE_SNOW[0] + r * cos, CAVE_SNOW[1] + r * sin];
            for at in [at, over(at)] { self.unit("FrostSnowman", 0, at, 270.0) }
        }
        // the squires: foes that do not fall, and a friend that wants healing
        for (x, y) in [(44.4, 34.6), (48.5, 36.4), (52.6, 34.6)] {
            self.unit("TargetHeroDummy", 12, [x, y], 270.0);
            self.unit("TargetHeroDummy", 11, over([x, y]), 270.0);
        }
        self.unit("HealingHeroDummy", 11, [37.0, 36.0], 300.0);
        self.unit("HealingHeroDummy", 12, over([37.0, 36.0]), 240.0);
        for (at, turn) in [([42.4, 38.4], 16.0), ([48.5, 40.2], 0.0), ([54.4, 38.6], -16.0)] { self.ours("Target", 0, at, turn, 1.1) }
        for (name, at, turn, scale) in [("Rack", [40.4, 34.2], 50.0, 1.0), ("Crates", [57.4, 36.6], 200.0, 0.9), ("Standard", [45.4, 39.4], 8.0, 0.95), ("Standard", [51.6, 39.4], -8.0, 0.95), ("Sled", [66.4, 39.4], 40.0, 0.9), ("DragonBones", [101.0, 34.2], 150.0, 0.72), ("Crates", [98.6, 37.6], 160.0, 0.8)] { self.ours(name, 0, at, turn, scale) }
        for at in [[43.6, 28.0], [54.0, 28.6], [79.8, 28.6], [97.6, 30.6]] {
            self.both("Storm_Doodad_KingsCrest_Campfire", 1, at, 0.0, 0.8, 0.0, Some(false));
            self.glow("LightOmniOrangeLarge", at, 1.1, 1.2);
        }
        for (at, _, name, variation) in PILLARS { self.ours(name, variation, at, at[0] * 40.0, 1.1) }
        // the heart of the tunnel
        for (x, y, v, scale) in [(0.0, 2.9, 2, 1.0), (-2.6, 3.4, 0, 0.8), (-4.4, -3.0, 1, 0.6)] { self.both("Storm_Doodad_Heaven_CrystalPatch", v, [CAVE_HEART[0] + x, CAVE_HEART[1] + y], 0.0, scale, 0.0, Some(false)) }
        for at in [[128.0, 30.0], [112.0, 28.0], [104.0, 30.0], [86.5, 33.0], [73.0, 38.0], [69.0, 26.5], [61.0, 34.0], [48.5, 31.0], [37.0, 37.6]] { self.glow("LightOmniCyan", at, 1.7, 1.8) }
        // stones, teeth of ice and crystals where the floor ends
        let mut rims: Vec<P> = Vec::new();
        for n in 0..9000 {
            let of = |salt: u32| hash(n, 21, salt);
            let at = [25.0 + of(2) * 103.0, 20.0 + of(3) * 25.0];
            let open = cave(at);
            if !(-2.6..-0.25).contains(&open) || rims.iter().any(|rim| far(*rim, at) < 2.3) || far(at, gate) < 4.6 || self.all.iter().any(|thing| far(thing.at.real(), at) < 1.5) { continue }
            let (turn, big) = (of(9) * 360.0, of(7));
            match (of(5) * 10.0) as i32 {
                // nothing tall on the side of the camera
                kind if hides(at) > 0.3 && kind > 4 => self.both("Storm_Doodad_Heaven_CrystalPatch", 4 + (of(6) * 3.0) as u16, at, turn, 0.8 + big * 0.4, 0.0, Some(false)),
                0..=4 => self.ours("Crag", (of(6) * 4.0) as u16, at, turn, (0.55 + big * 0.55) * (1.0 - 0.35 * hides(at))),
                5..=7 => self.ours("Stalagmite", (of(6) * 3.0) as u16, at, turn, 0.6 + big * 0.6),
                8 => self.ours("IceColumn", (of(6) * 2.0) as u16, at, turn, 0.7 + big * 0.3),
                _ => self.both("Storm_Doodad_Heaven_CrystalPatch", (of(6) * 7.0) as u16, at, turn, 0.55 + big * 0.4, 0.0, Some(false)),
            }
            rims.push(at);
        }
        // the rock between the caves is no plain: teeth and boulders stand on it, far enough from who walks
        for n in 0..9000 {
            let of = |salt: u32| hash(n, 23, salt);
            let at = [8.0 + of(2) * 120.0, 3.0 + of(3) * 43.0];
            let open = cave(at);
            let near = -open < 4.5;
            if open > -2.6 || rims.iter().any(|rim| far(*rim, at) < if near { 2.7 } else { 3.6 }) || far(at, gate) < 5.6 || far(at, MOUTH) < 7.0 { continue }
            // what stands between the camera and the floor stays low
            let hides = hides(at) > 0.2 || hides([at[0], at[1] + 3.0]) > 0.6;
            let (turn, big) = (of(9) * 360.0, (0.9 + of(7) * 1.1) * if hides { 0.42 } else if near { 0.8 } else { 1.0 });
            match (of(5) * 10.0) as i32 {
                kind if hides && kind > 5 => self.both("Storm_Doodad_Heaven_CrystalPatch", 4 + (of(6) * 3.0) as u16, at, turn, 0.9, 0.0, Some(false)),
                0..=5 => self.ours("Crag", (of(6) * 4.0) as u16, at, turn, big),
                6..=8 => self.ours("Stalagmite", (of(6) * 3.0) as u16, at, turn, big * 0.95),
                _ => self.both("Storm_Doodad_Heaven_CrystalPatch", (of(6) * 4.0) as u16, at, turn, big * 0.7, 0.0, Some(false)),
            }
            rims.push(at);
        }
        println!("{} rims in the caves of a side", rims.len());
    }
    /// The tree with the presents, the houses, the market around it.
    fn square(&mut self) {
        let c = SQUARE;
        let ring = |r: f64, turn: f64| { let (sin, cos) = turn.to_radians().sin_cos(); [c[0] + r * cos, c[1] + r * sin] };
        // someone flies over the roofs
        for (k, name) in ["LightOmniRed", "LightOmniGreen", "LightOmniBlue", "LightOmniYellow", "LightOmniRed", "LightOmniPurple"].into_iter().enumerate() {
            self.decor(name, 0, ring(6.0, k as f64 * 60.0 + 30.0), 0.0, 1.2, 1.2 + (k % 2) as f64 * 2.5, Some(false));
        }
        // a warm ring over the cobbles, one more light before the tree
        for k in 0..8 { self.decor("LightOmniOrangeLarge", 0, ring(9.5, f64::from(k) * 45.0), 0.0, 1.0, 2.6, Some(false)) }
        for x in [125.0, 131.0] { self.decor("LightOmniYellowLarge", 0, [x, 145.5], 0.0, 1.0, 4.0, Some(false)) }
        // the presents in heaps around the place where he stands, between the ways that lead to it: one fights within them
        for (heap, turn) in [38.0, 142.0, 218.0, 322.0].into_iter().enumerate() {
            for k in 0..7u16 {
                let of = |salt: u32| hash(i32::from(k), heap as i32, salt);
                let (r, turn) = (10.6 + of(2) * 2.2, turn + (f64::from(k) - 3.0) * 4.6 + of(1) * 2.0);
                self.decor("Storm_Doodad_WinterVeil2016_PresentStack", [0, 1, 4, 2, 3][(usize::from(k) + heap) % 5], ring(r, turn), of(3) * 360.0, 1.1 + of(4) * 0.6, 0.0, Some(false));
            }
        }
        for k in 0..12 {
            let turn = f64::from(k) * 30.0 + 15.0;
            self.decor("Storm_Doodad_WinterVeil2016_CandyCane", (k % 3) as u16, ring(9.4, turn), turn + 90.0, 0.85, 0.0, Some(false));
        }
        // houses behind it and at its sides, their faces to the square
        // snow lies on the dwarves' stone roofs, between them the high gables of the old town
        let (stone, gable) = ("Storm_Doodad_WCAV_Structure", "Storm_Doodad_WinterCrest_House");
        for (name, at, v, scale, room) in [
            (stone, [113.2, 166.8], 7, 0.62, 4.0), (gable, [118.0, 169.6], 6, 1.1, 3.2), (gable, [110.0, 162.2], 0, 1.15, 2.8), (stone, [122.6, 172.4], 5, 0.42, 3.0),
            (gable, [110.0, 146.4], 8, 1.0, 2.8), (stone, [112.4, 141.0], 1, 0.46, 3.6), (gable, [118.4, 138.2], 9, 0.95, 2.6),
        ] {
            self.both(name, v, at, facing(at, c), scale, 0.0, Some(true));
            self.taken.push((at, room));
        }
        // the market
        for (at, v, turn) in [([117.3, 160.6], 0, 40.0), ([115.0, 156.8], 2, 70.0), ([116.2, 146.0], 4, 125.0)] { self.both("Storm_Doodad_KingsCrest_Bazaar", v, at, turn, 0.9, 0.0, None) }
        for (at, turn) in [([121.7, 163.6], 20.0), ([117.2, 150.4], 0.0), ([121.6, 142.4], 0.0), ([123.4, 134.5], 0.0), ([123.4, 171.6], 0.0)] {
            self.both("Storm_Doodad_WinterCrest_LampPost", 0, at, turn, 1.0, 0.0, Some(false));
            self.both("LightOmniOrangeLarge", 0, at, 0.0, 0.8, 1.6, Some(false));
        }
        // wreaths on the lamps, a ring of curbstones around the tree
        for at in [[121.7, 163.6], [117.2, 150.4], [121.6, 142.4], [123.4, 134.5], [123.4, 171.6]] { self.both("Storm_Doodad_WinterVeil2016_Wreath", 0, [at[0], at[1] - 0.35], 0.0, 0.8, 0.4, Some(false)) }
        // lights over the streets
        for y in [133.8, 137.2, 169.8, 173.4] { self.decor("Storm_Doodad_WinterVeil2016_Lights", 5, [128.0, y], 0.0, 1.9, 1.2, Some(false)) }
        self.decor("StormWinterVeilVictorySnowman", 0, [119.4, 155.6], 20.0, 0.9, 0.0, Some(true));
        self.decor("Storm_Doodad_Snowbrawl_Reindeer", 0, [136.4, 157.2], 300.0, 1.0, 0.0, Some(true));
        self.decor("Storm_Doodad_Snowbrawl_Reindeer", 0, [138.6, 154.6], 285.0, 0.9, 0.0, Some(true));
        for (at, v, turn) in [([121.2, 157.6], 1, 200.0), ([122.4, 147.0], 3, 40.0), ([134.8, 147.4], 4, 320.0), ([118.6, 158.6], 0, 220.0)] { self.decor("Storm_Doodad_WinterCrest_Peasant_Male", v, at, turn, 1.0, 0.0, Some(false)) }
        for (at, v, turn) in [([123.4, 146.4], 0, 20.0), ([133.6, 146.6], 1, 340.0), ([137.0, 160.0], 2, 150.0)] { self.decor("Storm_Doodad_WinterCrest_Peasant_Female", v, at, turn, 1.0, 0.0, Some(false)) }
        for (at, v, turn) in [([120.2, 145.0], 0, 40.0), ([119.0, 162.6], 1, 200.0)] { self.both("Storm_Doodad_KingsCrest_Bench", v, at, turn, 1.0, 0.0, Some(false)) }
        for at in [[128.0, 153.0], [112.0, 150.0], [144.0, 150.0]] { self.decor("Storm_Doodad_WCAV_Snow", 0, at, 0.0, 1.0, 0.0, Some(false)) }
        // a small tree at every way in
        for at in [[121.8, 136.0], [114.0, 150.2]] {
            self.both("Storm_Doodad_WinterVeil2016_CookieTree", 0, at, 0.0, 1.0, 0.0, Some(false));
        }
        self.taken.push((SQUARE, 15.0));
    }
    fn lake(&mut self) {
        // she sleeps in the ice of the lake, an altar on either side of her
        self.unit(role::DRAGON, 0, LAKE, 270.0);
        for (at, who, turn) in [(ALTAR, Who::Blue, 0.0), (over(ALTAR), Who::Red, 180.0)] {
            self.unit(role::ALTAR, 0, at, turn);
            if let Some(thing) = self.all.last_mut() { thing.role = Some(Role::Altar { needs: Fixed::of(3.0), radius: Fixed::of(3.0), who }) }
            self.decor(if who == Who::Blue { "LightOmniBlue" } else { "LightOmniRed" }, 0, at, 0.0, 1.4, 1.5, Some(false));
        }
        // they come when a rule calls them
        for at in GIFTS {
            self.unit(role::OFFERING, 0, at, 270.0);
            if let Some(thing) = self.all.last_mut() {
                thing.role = Some(Role::Offering { again: Fixed::of(12.0) });
                thing.duty = Some(Duty { called: true, ..Duty::default() });
            }
        }
        // Two shallow arcs in the ice leave the approaches from the altars open.
        for side in [-1.0, 1.0] {
            for (dx, dy, scale) in [(1.35, 6.7, 0.72), (3.4, 6.05, 0.54), (5.0, 5.1, 0.32)] {
                let p = [LAKE[0] - dx, LAKE[1] + side * dy];
                self.both("Storm_Doodad_Heaven_CrystalPatch", 0, p, dx * 30.0, scale, -0.15, Some(false));
            }
            self.both("LightOmniCyan", 0, [LAKE[0] - 2.0, LAKE[1] + side * 5.85], 0.0, 1.2, 0.95, Some(false));
        }
        // stones frozen into the ice
        for (at, v, s) in [([117.6, 88.4], "AN", 0.5), ([119.4, 101.2], "Q", 0.5), ([122.8, 85.8], "J", 0.45)] { self.both(&format!("{JUNGLE}{v}"), 0, at, 40.0, s, -0.1, None) }
        for (at, turn) in [([122.0, 95.5], 20.0), ([126.5, 91.0], 80.0)] { self.both("Storm_Doodad_WCAV_IceShine", 0, at, turn, 0.9, 0.05, Some(false)) }
        for at in [[115.8, 99.6], [116.2, 86.0]] { self.both("LightOmniCyan", 0, at, 0.0, 1.0, 1.0, Some(false)) }
        for at in [[128.0, 94.0]] { self.decor("Storm_Doodad_WCAV_Snow", 1, at, 0.0, 1.0, 0.0, Some(false)) }
    }
    /// Gateways from the cores to the lanes and the quiet corners of the bases.
    fn bases(&mut self, plan: &Plan) {
        // A single, centred foundation under each core. Each of the three
        // streets leaves between a pair of beacons, with an open rear court.
        self.both("Storm_Doodad_Kingscrest_Ravencourt_CorePlatform", 0, CORE, 0.0, 1.02, -0.08, Some(false));
        // The stairs and rear arch are offset along the local X axis.
        // Turn the full platform towards each core, including its off-centre pivot.
        for (start, turn) in [(START, 90.0), (over(START), 270.0)] { self.decor(&format!("{OURS}Spawn"), 0, start, turn, 1.0, 0.0, Some(false)) }
        self.taken.push((START, 7.0));
        for sign in [-1.0, 1.0] {
            for p in [[CORE[0] + 10.5, M[1] + sign * 4.7], [CORE[0] - 4.7, M[1] + sign * 10.5], [CORE[0] + 4.7, M[1] + sign * 10.5]] {
                self.both("Storm_Doodad_KingsCrest_RavenCourt_WatchTowerPillar", 0, p, if sign > 0.0 { 0.0 } else { 180.0 }, 0.67, -0.12, Some(false));
                self.both("LightOmniOrangeLarge", 0, [p[0], p[1] - sign * 0.7], 0.0, 0.68, 1.94, Some(false));
            }
        }
        let nook = plan.nook(REST, 9.6);
        self.ours("Tent", 0, nook, facing(nook, REST), 1.2);
        self.taken.push((nook, 3.0));
        for (name, at, turn, scale) in [("Statue", [31.0, 112.4], 60.0, 1.0), ("Statue", [31.0, 135.6], 120.0, 1.0), ("Rack", [40.4, 146.0], 250.0, 1.0), ("Sled", [33.6, 142.0], 70.0, 1.0)] { self.ours(name, 0, at, turn, scale) }
        self.both("Storm_Doodad_KingsCrest_Campfire", 0, REST, 0.0, 1.1, 0.0, Some(false));
        self.both("LightOmniOrangeLarge", 0, REST, 0.0, 1.0, 1.0, Some(false));
        for (at, v, turn) in [([32.6, 146.2], 0, 90.0), ([36.0, 149.8], 1, 0.0)] { self.both("Storm_Doodad_KingsCrest_Bench", v, at, turn, 1.0, 0.0, Some(false)) }
        self.both("Storm_Doodad_WCAV_Tree", 1, [30.6, 150.4], 0.0, 1.4, 0.0, None);
        for k in 0..5u16 { self.both("Storm_Doodad_WinterVeil2016_PresentStack", k, [30.6 + f64::from(k) * 0.9 - 1.8, 148.2 + f64::from(k % 2) * 0.5], f64::from(k) * 70.0, 1.0, 0.0, Some(false)) }
        self.both("LightOmniOrangeLarge", 0, [30.6, 148.0], 0.0, 0.8, 1.6, Some(false));
        // Gate lighting is mounted on the piers. Keep both approaches clear.
    }
    /// The woods: whole rocks with their trees where there is room, then firs; mountains far around.
    fn woods(&mut self, plan: &Plan) {
        for (at, v, turn, scale) in [([30.0, 240.0], 1, 0.0, 1.0), ([82.0, 243.0], 0, 40.0, 1.0), ([128.0, 246.0], 1, 180.0, 1.05), ([4.0, 190.0], 0, 90.0, 1.0), ([0.0, 124.0], 1, 90.0, 1.0), ([3.0, 60.0], 0, 200.0, 1.0)] {
            self.both("Storm_Doodad_WCAV_Mountain", v, at, turn, scale, -1.0, Some(false));
        }
        let shut = |at: P, half: P, room: f64| (0..=4).all(|i| (0..=4).all(|j| plan.open([at[0] + half[0] * (f64::from(i) / 2.0 - 1.0), at[1] + half[1] * (f64::from(j) / 2.0 - 1.0)]) < -room));
        let mut blocks: Vec<(P, P)> = Vec::new();
        // outside of the map's square the large ones, inside of it what fits between the ways
        let large: [(&str, u16); 9] = [("AF", 0), ("AG", 1), ("AI", 0), ("G", 0), ("F", 1), ("J", 0), ("C", 0), ("AC", 0), ("C", 2)];
        let small: [(&str, u16); 20] = [("L", 0), ("AO", 0), ("E", 0), ("AE", 0), ("AI", 0), ("I", 0), ("N", 0), ("K", 0), ("AS", 12), ("AS", 10), ("AS", 8), ("AS", 14), ("AJ", 0), ("J", 0), ("AN", 0), ("AD", 0), ("Q", 0), ("AQ", 0), ("AR", 0), ("AR", 2)];
        for (set, all, tries, room) in [(OUTER, &large[..], 900, 5.0), (JUNGLE, &small[..], 9000, 0.1)] {
            for n in 0..tries {
                let of = |salt: u32| hash(n, 77, salt);
                let which = if set == JUNGLE { ((f64::from(n) / f64::from(tries)).powf(0.75) * all.len() as f64) as usize + usize::from(of(1) > 0.5) * 2 } else { (of(1) * all.len() as f64) as usize };
                let (name, v) = (format!("{set}{}", all[which % all.len()].0), all[which % all.len()].1);
                let at = [6.0 + of(2) * 122.0, 2.0 + of(3) * 242.0];
                let model = f64::from((of(4) * 4.0) as i32) * 90.0;
                let Some((half, _)) = self.body(&name, v, model, 1.0) else { continue };
                // the caves have stones of their own
                if at[1] - half[1] < 46.0 { continue }
                let shrunk = half.map(|half| half * 0.86);
                let is_apart = blocks.iter().all(|(other, wide)| (other[0] - at[0]).abs() > (wide[0] + half[0]) * 0.86 || (other[1] - at[1]).abs() > (wide[1] + half[1]) * 0.86);
                if at[0] + half[0] < M[0] + 0.5 && is_apart && shut(at, shrunk, room) && self.taken.iter().all(|(p, r)| (p[0] - at[0]).abs() > half[0] + r || (p[1] - at[1]).abs() > half[1] + r) {
                    self.block(&name, v, at, model, 1.0);
                    blocks.push((at, half));
                }
            }
        }
        println!("{} blocks on a side", blocks.len());
        // firs in what is left; none so near that it hides those who walk behind it
        let mut firs: Vec<P> = Vec::new();
        for n in 0..26000 {
            let of = |salt: u32| hash(n, 5, salt);
            let at = [8.0 + of(2) * 120.0, 47.0 + of(3) * 190.0];
            let open = plan.open(at);
            let inside = blocks.iter().any(|(p, half)| (p[0] - at[0]).abs() < half[0] * 0.8 && (p[1] - at[1]).abs() < half[1] * 0.8);
            let deep = open < -7.0;
            if open > -1.5 || inside || firs.iter().any(|fir| far(*fir, at) < if deep { 4.2 } else { 3.0 }) || self.taken.iter().any(|(p, r)| far(*p, at) < r + 1.0) || open < -26.0 { continue }
            let snowy = of(6) < 0.72;
            let scale = (0.8 + of(7) * 0.45) * if open > -3.0 { 0.85 } else { 1.05 };
            if of(10) < 0.62 {
                // the low ones to the edge, where one walks behind them
                let which = if open > -3.2 { [3, 1][(of(8) * 2.0) as usize % 2] } else { (of(8) * 3.0) as u16 };
                self.ours("Fir", which, at, of(9) * 360.0, scale * 1.08);
            } else {
                self.both(if snowy { "Storm_Doodad_WCAV_SnowTree" } else { "Storm_Doodad_WCAV_Tree" }, (of(8) * 3.0) as u16, at, of(9) * 360.0, scale, 0.0, Some(false));
            }
            firs.push(at);
        }
        println!("{} firs on a side", firs.len());
        // stones and frozen grass along the rims
        let mut rims: Vec<P> = Vec::new();
        for n in 0..14000 {
            let of = |salt: u32| hash(n, 9, salt);
            let at = [25.0 + of(2) * 103.0, 45.0 + of(3) * 172.0];
            let open = plan.open(at);
            if !(-1.3..0.4).contains(&open) || yard(at).0 > -2.5 || (far(at, CORE) - RING).abs() < 2.5 || rims.iter().any(|rim| far(*rim, at) < 3.6) || self.all.iter().any(|thing| far(thing.at.real(), at) < 2.2) { continue }
            match (of(5) * 10.0) as i32 {
                0..=2 => self.ours("Crag", (of(6) * 4.0) as u16, at, of(9) * 360.0, 0.34 + of(7) * 0.34),
                3..=5 => self.block(&format!("{JUNGLE}{}", ["Q", "AN", "J", "AJ", "Q"][(of(6) * 5.0) as usize % 5]), 0, at, of(9) * 360.0, 0.24 + of(7) * 0.24),
                6 => self.both("Storm_Doodad_WCAV_Rocks", (of(6) * 2.0) as u16, at, of(9) * 360.0, 1.2 + of(7), 0.0, Some(false)),
                _ => self.both("Storm_Doodad_WCAV_Foliage", (of(6) * 7.0) as u16, at, of(9) * 360.0, 0.9 + of(7) * 0.4, 0.0, Some(false)),
            }
            rims.push(at);
        }
        println!("{} rims on a side", rims.len());
    }
    /// Where the ways cross and beside the lanes: tall grass to hide in.
    fn bushes(&mut self, plan: &Plan) {
        let groups = [
            // where the paths to the camps leave the lanes and the middle
            ([87.0, 165.0], 1, 2), ([87.0, 82.0], 1, 2), ([86.0, 134.0], 1, 2), ([86.0, 112.0], 1, 2),
            // before the square and the lake
            ([109.0, 153.0], 1, 2), ([112.0, 90.0], 2, 1), ([107.0, 161.0], 1, 2),
            // along the lanes, before the forts' gates
            ([118.0, 187.0], 2, 1), ([119.0, 118.0], 2, 1), ([119.0, 130.5], 2, 1), ([117.0, 60.0], 2, 1),
            // before the bells
            ([73.0, 151.0], 1, 1), ([73.0, 97.0], 1, 1),
        ];
        let mut put = 0;
        for (at, wide, high) in groups {
            let at: P = at;
            for j in 0..high {
                for i in 0..wide {
                    let p = [at[0].round() + f64::from(i) * 2.0, at[1].round() + f64::from(j) * 2.0];
                    if plan.open(p) < 0.2 { continue }
                    self.both("Storm_Doodad_WCAV_Curtain_Large", (i + j) as u16 % 2, p, f64::from((i + j) % 4) * 90.0, 1.0, 0.0, Some(false));
                    put += 1;
                }
            }
        }
        println!("{put} bushes on a side");
    }
    /// What there is to fight for: the tree of the square, and who sleeps in the lake.
    fn rules(&mut self) {
        let named = |project: &Project, name: &str| project.things().filter(|(_, thing)| thing.what.name() == name).map(|(id, thing)| (id, thing.at.real())).collect::<Vec<_>>();
        let (gifts, altars, dragon) = (named(&self.project, role::OFFERING), named(&self.project, role::ALTAR), named(&self.project, role::DRAGON)[0].0);
        assert_eq!((gifts.len(), altars.len()), (4, 2));
        let says = |text: &str, seconds: f64| Deed::Says { text: text.to_owned(), seconds: Fixed::of(seconds) };
        let looks = |text: &str| Deed::Shows { shot: Shot { at: at([LAKE[0] - 3.0, LAKE[1]]), turn: Angle::of(90.0), steep: Angle::of(46.0), distance: Fixed::of(52.0), text: text.to_owned(), flies: Fixed::of(1.0), stays: Fixed::of(3.0), ..Shot::default() } };
        let come: Vec<Deed> = gifts.iter().map(|gift| Deed::Calls { what: gift.0 }).collect();
        let mut first = vec![says("Подношения появились! Сдайте три на свой алтарь у озера, и Синдрагоса проснётся", 7.0), looks("Синдрагоса спит во льду")];
        first.extend(come.iter().cloned());
        let mut rules = vec![
            Rule { id: 1, name: "Добро пожаловать".into(), when: When::Begins, wait: Fixed::of(4.0), again: false, does: vec![says("Хранительница встряхивает ветви и выпускает корни. Отойдите от ёлки, когда она начнёт зарываться.", 6.0)] },
            Rule { id: 2, name: "Подношения".into(), when: When::Begins, wait: Fixed::of(40.0), again: false, does: first },
        ];
        for (who, side) in [(Who::Blue, "Синие"), (Who::Red, "Красные")] {
            let altar = altars.iter().find(|altar| (altar.1[0] < M[0]) == (who == Who::Blue)).expect("an altar").0;
            let id = rules.len() as u32 + 1;
            let little = side.to_lowercase();
            rules.push(Rule { id, name: format!("Синдрагоса: {little}"), when: When::Taken { what: altar, who }, wait: Fixed::of(0.5), again: true, does: vec![
                says(&format!("{side} пробудили Синдрагосу! Их герои окутаны стужей"), 6.0), looks(""),
                Deed::Flies { what: dragon, who, seconds: Fixed::of(20.0) }, Deed::Chills { who, seconds: Fixed::of(60.0), heroes: 15, others: 25 },
            ] });
            // what was brought is gone, and what lies there too; the next ones come when she sleeps again
            let mut over: Vec<Deed> = gifts.iter().map(|gift| Deed::Removes { what: gift.0 }).collect();
            over.extend(altars.iter().map(|altar| Deed::Gives { what: altar.0, who: Who::Any }));
            rules.push(Rule { id: id + 1, name: format!("Алтари пусты: {little}"), when: When::Follows { rule: id }, wait: Fixed::of(2.0), again: true, does: over });
            let mut again = vec![says("Подношения появились снова", 5.0)];
            again.extend(come.iter().cloned());
            rules.push(Rule { id: id + 2, name: format!("Подношения снова: {little}"), when: When::Follows { rule: id }, wait: Fixed::of(120.0), again: true, does: again });
        }
        // the secret: a seal of ice that weakens with every bell (map.galaxy), and what waits behind it
        let (seal, drake) = (named(&self.project, "FrostSeal")[0].0, named(&self.project, "VehicleDragon")[0].0);
        let mut tell = |name: &str, when: When, again: bool, text: &str, seconds: f64| {
            let id = rules.len() as u32 + 1;
            rules.push(Rule { id, name: name.into(), when, wait: Fixed::of(0.0), again, does: vec![says(text, seconds)] });
        };
        for (percent, text) in [
            (85, "Где-то под долиной отозвался лёд… Колокол 1 из 4"), (60, "Гул идёт по замёрзшей земле. Колокол 2 из 4"),
            (35, "Южнее нижней линии что-то треснуло. Колокол 3 из 4"), (10, "Ледяная печать пала! Пещеры под долиной открыты, вход южнее нижней линии"),
        ] { tell("Колокола", When::Weakens { what: seal, percent }, false, text, 6.0) }
        tell("У пещеры", When::Enters { who: Who::Any, at: at([MOUTH[0], MOUTH[1] + 1.0]), radius: Fixed::of(4.5) }, false, "Над входом вырезаны четыре колокола. Такие же висят в чащах за фортами…", 6.0);
        tell("Пещеры", When::Enters { who: Who::Blue, at: at([CAVE_IN[0], CAVE_IN[1]]), radius: Fixed::of(6.0) }, false, "Налево снеговики и оруженосцы для тренировки, направо туннель к соседям", 7.0);
        tell("Пещеры красных", When::Enters { who: Who::Red, at: at(over(CAVE_IN)), radius: Fixed::of(6.0) }, false, "Направо снеговики и оруженосцы для тренировки, налево туннель к соседям", 7.0);
        for (who, side) in [(Who::Blue, "Синие"), (Who::Red, "Красные")] {
            tell("Гнездо", When::Taken { what: drake, who }, true, &format!("{side} освободили ледяного драконида! Он ждёт всадника в гнезде над верхней линией"), 6.0);
        }
        self.project.rules = rules;
        // for a trial of the towns alone: the red upper ones fall one after another
        if std::env::var_os("FALLS").is_some() {
            let halls: Vec<Id> = [[TOWNS[1].put(-11.0, 5.5)[0], TOWNS[1].put(-11.0, 5.5)[1]], TOWNS[0].put(-11.0, 5.5)].map(over).iter().filter_map(|place| self.project.things().find(|(_, thing)| thing.what.name().contains("TownTownHall") && far(thing.at.real(), [place[0], place[1] + LIFT]) < 1.0).map(|(id, _)| id)).collect();
            assert_eq!(halls.len(), 2);
            for (k, what) in halls.into_iter().enumerate() {
                self.project.rules.push(Rule { id: 20 + k as u32, name: "Проба".into(), when: When::Begins, wait: Fixed::of(20.0 + 10.0 * k as f64), again: false, does: vec![Deed::Strikes { what, percent: 100 }] });
            }
        }
    }
    /// A flight over the valley before it is played.
    fn film(&mut self) {
        let shot = |at: P, turn: f64, steep: f64, distance: f64, text: &str, flies: f64, stays: f64| Shot { at: crate::at(at), turn: Angle::of(turn), steep: Angle::of(steep), distance: Fixed::of(distance), text: text.to_owned(), flies: Fixed::of(flies), stays: Fixed::of(stays), ..Shot::default() };
        self.project.intro = vec![
            shot([128.0, 150.0], 90.0, 34.0, 30.0, "Новогодняя долина — Ледяная корона", 0.0, 2.5),
            shot([128.0, 153.0], 90.0, 48.0, 46.0, "Захватите лагерь у ёлки, и Хранительница пойдёт по линии за вас", 2.5, 1.5),
            shot([128.0, 94.0], 90.0, 50.0, 48.0, "Синдрагоса во льду. Три подношения на свой алтарь разбудят её", 2.5, 1.5),
            shot([128.0, 202.0], 90.0, 44.0, 36.0, "Гнездо: победите стражей и оседлайте ледяного драконида", 2.5, 1.5),
            shot([60.0, 124.0], 90.0, 56.0, 40.0, "Ваша крепость", 2.5, 0.8),
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_fronts_meet_the_rock_and_have_open_rear_flanks() {
        let plan = Plan::new();
        let mut count = 0;
        for town in TOWNS {
            let mut origins = vec![town.gate, over(town.gate)];
            if town.gate[1] != M[1] {
                origins.extend([down(town.gate), down(over(town.gate))]);
            }
            for [x, y] in origins {
                count += 1;
                let direction = (M[0] - x).signum();
                for i in -19..=0 {
                    let along = x + direction * (f64::from(i) + 0.5);
                    for side in [-1.0, 1.0] {
                        let edge = [along, y + side * HALF];
                        if i == 0 { assert!(rampart(edge), "gap at {edge:?}"); }
                        if i == -11 { assert!(!rampart(edge) && plan.open(edge) > 0.0, "box at {edge:?}"); }
                        let street = [along, y + side * 1.5];
                        assert!(!rampart(street) && plan.open(street) > 0.0, "blocked at {street:?}");
                    }
                }
            }
        }
        assert_eq!(count, 12);
    }

    #[test]
    fn marked_routes_are_open_on_both_sides() {
        let plan = Plan::new();
        for (path, _) in CUTS {
            for pair in path.windows(2) {
                for step in 0..=32 {
                    let t = f64::from(step) / 32.0;
                    let p = [0, 1].map(|i| pair[0][i] + t * (pair[1][i] - pair[0][i]));
                    assert!(plan.open(p) > 1.0 && !rampart(p), "pinch at {p:?}");
                    assert!((plan.open(p) - plan.open(over(p))).abs() < 1e-8);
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
