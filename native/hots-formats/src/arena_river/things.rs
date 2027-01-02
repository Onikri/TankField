//! What stands on the land: the buildings, the woods, the stones, and the script that makes a match of it.
use super::layout::{chance, from_lines, ramp, waves, LANES, PITS, WALLS};
use super::*;

/// Something to look at that the simulation knows nothing of (`ObjectDoodad`).
pub struct Thing {
    /// The model's folder and file in the installed game, `Assets\Doodads\NAME\NAME.m3`; of the ones that begin with `storm_building`, `Assets\Buildings`.
    pub kind: String,
    /// How many files the model has (`NAME_00.m3` and on), 1: only `NAME.m3`.
    pub of: u32,
    pub which: u32,
    pub place: P,
    /// Above the ground.
    pub up: f32,
    pub turn: f32,
    pub size: f32,
    /// Its colours times this, 255 being as they are (`TintColor`).
    pub tint: [u8; 3],
}
const PLAIN: [u8; 3] = [255; 3];

/// Twelve in a row, and a second lot of rows beside the first when there is no more room.
pub fn rows(zoo: &[(String, u32, f32)]) -> Vec<Thing> {
    const STEP: f32 = 7.0;
    let (mut out, mut row) = (Vec::new(), 0);
    let lines = ((SQUARE[3] - SQUARE[1]) as f32 / STEP) as u32 - 1;
    for (kind, of, size) in zoo {
        for which in 0..*of {
            let (row, column) = (row + which / 12, which % 12);
            let place = [
                SQUARE[0] as f32 + 6.0 + (row / lines) as f32 * 92.0 + column as f32 * STEP,
                SQUARE[3] as f32 - 6.0 - (row % lines) as f32 * STEP,
            ];
            out.push(Thing { kind: kind.clone(), of: *of, which, place, up: 0.0, turn: 0.0, size: *size, tint: PLAIN });
        }
        row += of.div_ceil(12);
    }
    out
}

/// A model: its name behind `storm_doodad_`, how many files it has, and the ones of them that are meant.
type Kind = (&'static str, u32, &'static [u32]);
// Trees of the living country: firs, round ones, with orange and rosy ones between them.
const FIRS: Kind = ("ds19_trees", 12, &[0, 1, 2, 3, 4, 5, 6, 7]);
const ROUND: Kind = ("kingscrest_gardens_tree_a", 8, &[0, 1, 2, 3, 4, 5, 6, 7]);
const FULL: Kind = ("kingscrest_gardens_tree", 8, &[0, 1, 2, 3, 4, 5, 6, 7]);
const AUTUMN: Kind = ("kingscrest_ravencourt_tree", 9, &[0, 1, 2, 3, 5, 7]);
const ROSY: Kind = ("owhana_trees", 35, &[1, 14, 17]);
const BUSHES: Kind = ("kingscrest_gardenbush", 12, &[0, 1, 3, 4, 5, 7]);
const GREEN: Kind = ("ds19_bush", 13, &[1, 3, 4, 5, 6, 7, 8]);
// The dead country's: bare ones, and the autumn ones dyed red.
const BARE: Kind = ("kingscrest_ravencourt_tree", 9, &[6, 8]);
const CROOKED: Kind = ("wintercrest_hauntedtree", 10, &[0, 2, 4, 8]);
const RED: Kind = ("kingscrest_ravenbush", 4, &[0, 1, 2, 3]);
// Stones: the same ones brown and white, big to small.
const BROWN_BIG: Kind = ("scbraxis_rockcliff", 25, &[4, 5, 6, 7, 8]);
/// The same ones white, to be dyed the colour of sand.
const SAND_BIG: Kind = ("wcav_rockcliff", 21, &[4, 5, 6, 7, 8]);
const BROWN: Kind = ("scbraxis_rockcliff", 25, &[5, 7, 8]);
const BROWN_SMALL: Kind = ("scbraxis_rockcliff", 25, &[9, 10, 11]);
const WHITE: Kind = ("wcav_rockcliff", 21, &[4, 5, 7, 8]);
/// Those that stand upright, for the rings.
const STANDING: Kind = ("wcav_rockcliff", 21, &[4, 7, 8]);
const WHITE_SMALL: Kind = ("kingscrest_bigchunkyrock", 6, &[0, 1, 2, 3, 4, 5]);
const STEPS: Kind = ("luxoria_stoneblocks", 17, &[8]);
const LILIES: Kind = ("kingscrest_waterplant", 12, &[0, 1, 2, 6]);
// The bases.
const WHITE_WALL: Kind = ("heaven_outerwall", 38, &[6]);
const BLACK_WALL: Kind = ("hell_outerwall", 38, &[6]);
const BLUE_TREE: Kind = ("heaven_tree", 5, &[0, 1, 2, 3, 4]);
const TEAL: Kind = ("wintercrest_tree", 9, &[0, 1, 2, 3, 4, 5]);
const PALE: Kind = ("wintercrest_tree", 9, &[2, 4]);
const SPIKES: Kind = ("hell_outerwall", 38, &[3]);
const GRASS: Kind = ("ds19_grass", 8, &[0, 1, 2, 3, 4, 5, 6, 7]);
const FLOWERS: Kind = ("kingscrest_flowers", 14, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
const LAVA: Kind = ("hell_junglekit_rocks", 17, &[6, 7, 8, 9]);

struct Garden<'a> { land: &'a Land, out: Vec<Thing> }
impl Garden<'_> {
    /// One of the kind's files, which one being the place's own chance.
    fn put(&mut self, (name, of, some): Kind, place: P, up: f32, turn: f32, size: f32, tint: [u8; 3]) {
        let which = some[(chance((place[0] * 16.0) as i32, (place[1] * 16.0) as i32, 90) * some.len() as f32) as usize % some.len()];
        self.out.push(Thing { kind: format!("storm_doodad_{name}"), of, which, place, up, turn, size, tint });
    }
    /// Turned anyhow, of a size between two.
    fn drop(&mut self, kind: Kind, p: P, up: f32, [low, high]: [f32; 2], tint: [u8; 3]) {
        let at = p.map(|v| (v * 16.0) as i32);
        self.put(kind, p, up, chance(at[0], at[1], 91) * std::f32::consts::TAU, low + (high - low) * chance(at[0], at[1], 92), tint);
    }
    /// Every place of a net this wide, none exactly on it, with a number of its own from 0 to 1.
    fn net(step: f32, salt: u32) -> impl Iterator<Item = (P, f32)> {
        let [w, h] = SIZE.map(|n| (n as f32 / step) as i32);
        (0..w * h).map(move |i| {
            let (x, y) = (i % w, i / w);
            let off = |k: u32| (chance(x, y, salt + k) - 0.5) * 0.75 + 0.5;
            ([(x as f32 + off(1)) * step, (y as f32 + off(2)) * step], chance(x, y, salt + 3))
        })
    }
    fn woods(&mut self) {
        let land = self.land;
        for (p, luck) in Self::net(2.5, 10) {
            let (open, far, dead) = (land.open(p), land.outside(p), land.dead(p));
            if land.pond(p) < 1.5 || land.wall(p) < 1.6 { continue }
            let grove = waves(p, 16.0, 11);
            if far < 0.0 && open > 0.8 && land.blocked(p) {
                if dead {
                    match luck {
                        l if l < 0.66 => self.drop(BARE, p, 0.0, [1.0, 1.55], [150, 120, 120]),
                        l if l < 0.76 => self.drop(CROOKED, p, 0.0, [0.7, 1.0], [170, 130, 130]),
                        l if l < 0.76 + 0.14 * (1.0 + grove) => self.drop(AUTUMN, p, 0.0, [0.45, 0.8], [255, 70, 50]),
                        _ => {}
                    }
                } else {
                    match luck {
                        l if l < 0.04 => self.drop(ROSY, p, 0.0, [0.9, 1.2], PLAIN),
                        l if l < 0.10 => self.drop(PALE, p, 0.0, [0.7, 0.9], PLAIN),
                        l if l < 0.15 => self.drop(AUTUMN, p, 0.0, [0.8, 1.1], PLAIN),
                        l if l < 0.95 && grove > 0.0 => self.drop(FIRS, p, 0.0, [0.8, 1.2], PLAIN),
                        l if l < 0.55 => self.drop(ROUND, p, 0.0, [0.8, 1.15], PLAIN),
                        l if l < 0.95 => self.drop(FULL, p, 0.0, [0.8, 1.15], PLAIN),
                        _ => {}
                    }
                }
            } else if (0.0..13.0).contains(&far) {
                // The feet of the hills: woods in the south, bare trunks in the north.
                // The blue mist of the first base goes on in the woods around its corner.
                let blue = ramp(62.0, 48.0, (p[0] - 34.0).hypot(p[1] - 48.0)) > waves(p, 6.0, 13).abs();
                match (dead, luck) {
                    (true, l) if l < 0.30 => self.drop(BARE, p, -0.2, [0.9, 1.4], [120, 90, 90]),
                    (true, l) if l > 0.86 => self.drop(AUTUMN, p, -0.2, [0.5, 0.9], [255, 60, 45]),
                    (false, l) if blue && l < 0.62 => self.drop(if l < 0.04 { BLUE_TREE } else if l < 0.3 { TEAL } else { PALE }, p, -0.2, [0.9, 1.3], PLAIN),
                    (false, l) if l < if p[0] > 150.0 && far > 3.0 { 0.16 } else { 0.62 } => self.drop(if chance((p[0] * 8.0) as i32, (p[1] * 8.0) as i32, 14) < 0.65 { FIRS } else { ROUND }, p, -0.2, [0.8, 1.2], [190, 205, 190]),
                    _ => {}
                }
            }
        }
        for (p, luck) in Self::net(2.0, 20) {
            let (open, far, dead) = (land.open(p), land.outside(p), land.dead(p));
            if far > -0.5 || land.pond(p) < 0.6 || land.wall(p) < 1.2 || !(0.45..1.5).contains(&open) { continue }
            // Low trees where there is no room for the woods.
            if open > 0.6 && open < 1.2 && luck > 0.62 && land.blocked(p) {
                let l = (luck - 0.62) / 0.38;
                if dead { self.drop(if l < 0.8 { BARE } else { CROOKED }, p, 0.0, [0.6, 0.9], [150, 120, 120]) } else { self.drop(if l < 0.5 { FIRS } else if l < 0.9 { ROUND } else { AUTUMN }, p, 0.0, [0.55, 0.75], PLAIN) }
            } else if dead {
                if luck < 0.34 { self.drop(RED, p, 0.0, [0.7, 1.1], [255, 70, 55]) } else if luck < 0.44 { self.drop(BROWN_SMALL, p, -0.2, [0.35, 0.7], [120, 105, 105]) }
            } else if luck < 0.3 { self.drop(GREEN, p, 0.0, [0.8, 1.2], PLAIN) } else if luck < 0.5 { self.drop(BUSHES, p, 0.0, [0.7, 1.1], PLAIN) } else if luck < 0.57 { self.drop(WHITE_SMALL, p, -0.2, [0.3, 0.6], PLAIN) }
        }
    }
    /// Grass and flowers where one walks, off the bare earth.
    fn meadows(&mut self) {
        let land = self.land;
        for (p, luck) in Self::net(2.2, 80) {
            let road = land.road(p).min(land.path(p));
            if land.dead(p) || land.outside(p) > -0.5 || land.water(p) < 0.6 || land.pond(p) < 0.6 || road < -0.4 || land.wall(p) < 1.0 || near_a_building(p) { continue }
            if luck < 0.22 { self.drop(GRASS, p, 0.0, [0.8, 1.2], PLAIN) } else if luck < 0.27 { self.drop(FLOWERS, p, 0.0, [0.8, 1.1], PLAIN) }
        }
    }
    fn banks(&mut self) {
        let land = self.land;
        for (p, luck) in Self::net(1.9, 30) {
            let (water, dead) = (land.water(p).min(land.pond(p)), land.dead(p));
            if land.outside(p) > 1.0 || land.road(p) < 1.2 || land.path(p) < 0.9 || land.base(p) < 1.0 { continue }
            if land.on_the_rocks(p) && land.water(p) < 1.9 {
                let big = luck < 0.6;
                if luck < 0.9 { self.drop(if big { BROWN } else { BROWN_SMALL }, p, -0.5, if big { [0.32, 0.55] } else { [0.8, 1.3] }, [92, 86, 96]) }
            } else if (0.1..1.7).contains(&water) {
                if !dead && luck < 0.34 { self.drop(if luck < 0.07 { WHITE } else { WHITE_SMALL }, p, -0.4, if luck < 0.07 { [0.2, 0.35] } else { [0.45, 0.9] }, [235, 228, 215]) }
            } else if (-2.6..-0.6).contains(&water) && luck < 0.10 {
                self.put(LILIES, p, WATER_AT - land.height(p), luck * 60.0, 1.0, PLAIN);
            }
        }
    }
    /// The hills: stones on them, brown in the west, blue and dark around the first base, the colour of sand in the south-east, dark red in the north.
    fn hills(&mut self) {
        let land = self.land;
        let tint = |[x, y]: P| -> [u8; 3] {
            if land.dead([x, y]) { [150, 66, 60] } else if x > 130.0 { [164, 116, 82] } else if y > 90.0 { [190, 160, 145] } else { [96, 120, 140] }
        };
        for (p, luck) in Self::net(6.6, 40) {
            let far = land.outside(p);
            // Low in the south, from where one looks, and the higher the nearer to the east's sand.
            let south = p[1] < SQUARE[1] as f32 && p[0] < 150.0;
            if (4.0..27.0).contains(&far) && luck < if south { 0.4 } else { 0.92 } {
                self.drop(if !land.dead(p) && p[0] > 130.0 { SAND_BIG } else { BROWN_BIG }, p, -1.5, if south { [0.5, 0.9] } else { [1.1, 2.0] }, tint(p));
            }
        }
        for (p, luck) in Self::net(3.6, 50) {
            let far = land.outside(p);
            let south = p[1] < SQUARE[1] as f32 + 2.0 && p[0] < 150.0;
            if (0.6..4.4).contains(&far) && land.water(p) > 0.5 && luck < if south { 0.35 } else { 0.75 } {
                self.drop(if !land.dead(p) && p[0] > 130.0 { WHITE } else { BROWN }, p, -0.8, if south { [0.3, 0.5] } else { [0.45, 0.85] }, tint(p));
            }
        }
    }
    /// The stone rings of the river, each open to one side, and the round places' slabs.
    fn places(&mut self) {
        for (n, ([x, y, r], gap)) in PITS.into_iter().enumerate() {
            let (c, r) = (at(x, y), r * 0.18);
            for i in 0..16 {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                let off = (a / std::f32::consts::FRAC_PI_2 - gap + 6.0).rem_euclid(4.0) - 2.0;
                if off.abs() < 0.5 { continue }
                self.drop(STANDING, [c[0] + a.cos() * r, c[1] + a.sin() * r], -0.5, [0.55, 0.8], if n == 0 { [88, 104, 118] } else { [186, 188, 192] });
            }
        }
        for (name, of, which, x, y, turn, size, tint) in PLACES {
            let place = at(x, y);
            self.out.push(Thing { kind: format!("storm_doodad_{name}"), of, which, place, up: 0.0, turn, size, tint });
        }
    }
    /// The lights of the bases, blue and red, as the game's gardens have theirs (`LightOmniBlueLarge` 1.5 large, near the ground), and clouds at the ends of the world.
    fn air(&mut self) {
        let mut put = |kind: &str, of: u32, which: u32, place: P, up: f32, size: f32, tint: [u8; 3]| {
            self.out.push(Thing { kind: kind.into(), of, which, place, up, turn: 3.37, size, tint });
        };
        for (p, luck) in Self::net(9.0, 70) {
            // The first base's stand around the fountain.
            if self.land.base(p) > -1.0 || !self.land.dead(p) && (p[0] - 40.0).hypot(p[1] - 52.0) > 30.0 { continue }
            put(if self.land.dead(p) { "LightOmniRedLarge" } else if luck < 0.5 { "LightOmniBlueLarge" } else { "LightOmniCyanLarge" }, 1, 0, p, 1.0, 1.5, PLAIN);
        }
        // The red of the second base over the country before it.
        for (p, luck) in Self::net(15.0, 74) {
            if self.land.dead(p) && self.land.base(p) > 2.0 && self.land.outside(p) < 12.0 && luck < ramp(230.0, 330.0, p[0] + p[1]) { put("LightOmniRedLarge", 1, 0, p, 4.0, 2.6, PLAIN) }
        }
        for (x, y, size, tint) in CLOUDS { put("Storm_Doodad_Heaven_Clouds", 1, 0, [x, y], 4.0, size, tint) }
    }
    /// The walls of the bases, piece by piece.
    fn walls(&mut self) {
        for (team, lines) in WALLS.iter().enumerate() {
            for line in *lines {
                for ends in line.windows(2) {
                    let [a, b] = [at(ends[0][0], ends[0][1]), at(ends[1][0], ends[1][1])];
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let pieces = (dx.hypot(dy) / 6.2).round().max(1.0);
                    // A piece is 5.2 long.
                    let size = (dx.hypot(dy) / pieces / 4.8).clamp(0.9, 1.35);
                    let pieces = pieces as u32;
                    for i in 0..pieces {
                        let t = (i as f32 + 0.5) / pieces as f32;
                        // The piece lies along x as it is.
                        self.put([WHITE_WALL, BLACK_WALL][team], [a[0] + dx * t, a[1] + dy * t], 0.0, dy.atan2(dx), size, PLAIN);
                    }
                }
            }
        }
    }
    /// Stone steps wherever a lane or a path goes down into the water.
    fn stairs(&mut self) {
        let land = self.land;
        for line in land.ways() {
            for s in line.windows(2) {
                let (a, b) = ([s[0][0], s[0][1]], [s[1][0], s[1][1]]);
                let (wa, wb) = (land.water(a), land.water(b));
                if (wa < 0.0) == (wb < 0.0) { continue }
                let t = wa / (wa - wb);
                let mut to = [b[0] - a[0], b[1] - a[1]];
                let long = to[0].hypot(to[1]);
                to = to.map(|v| v / long * if wb < 0.0 { 1.0 } else { -1.0 }); // towards the water
                let edge = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let dead = land.dead(edge);
                let across = ((s[0][2] * 2.0) / 4.0).round().max(1.0) as i32;
                for step in 0..4 {
                    for k in 0..across {
                        let (d, side) = (step as f32 * 0.85 - 1.0, (k as f32 - (across - 1) as f32 / 2.0) * 4.0);
                        let p = [edge[0] + to[0] * d - to[1] * side, edge[1] + to[1] * d + to[0] * side];
                        self.put(STEPS, p, -0.55, to[0].atan2(-to[1]), 1.0, if dead { [105, 125, 190] } else { [205, 220, 255] });
                    }
                }
            }
        }
    }
    fn bases(&mut self) {
        let land = self.land;
        for (p, luck) in Self::net(4.2, 60) {
            if land.road(p) < 2.0 || land.wall(p) < 2.0 || !land.solid(p) || land.behind_a_wall(p) { continue }
            if land.dead(p) {
                match luck {
                    l if l < 0.25 => self.drop(SPIKES, p, -0.3, [1.6, 2.4], [150, 110, 110]),
                    l if l < 0.8 => self.drop(STANDING, p, -0.4, [0.4, 0.75], [70, 44, 48]),
                    _ => self.drop(LAVA, p, -0.1, [1.0, 1.8], PLAIN),
                }
            } else if luck < 0.35 { self.drop(BLUE_TREE, p, 0.0, [0.8, 1.1], PLAIN) } else if luck < 0.75 { self.drop(TEAL, p, 0.0, [0.9, 1.3], PLAIN) } else { self.drop(WHITE, p, -0.3, [0.25, 0.4], PLAIN) }
        }
        // Behind the walls: pale trees and white stones in the first base, black stones and trunks in the second.
        for (p, luck) in Self::net(1.9, 64) {
            if !land.behind_a_wall(p) || !land.solid(p) || land.wall(p) < 1.2 { continue }
            match (land.dead(p), luck) {
                (false, l) if l < 0.42 => self.drop(PALE, p, 0.0, [0.55, 0.8], PLAIN),
                (false, l) if l < 0.55 => self.drop(ROSY, p, 0.0, [0.6, 0.8], PLAIN),
                (false, l) if l < 0.75 => self.drop(WHITE_SMALL, p, -0.2, [0.5, 0.9], [235, 240, 255]),
                (true, l) if l < 0.4 => self.drop(STANDING, p, -0.4, [0.2, 0.4], [70, 44, 48]),
                (true, l) if l < 0.65 => self.drop(BARE, p, 0.0, [0.7, 1.0], [120, 90, 90]),
                (true, l) if l < 0.8 => self.drop(RED, p, 0.0, [0.7, 1.1], [255, 70, 55]),
                _ => {}
            }
        }
    }
}
const MIST: [u8; 3] = [196, 222, 255];
const SMOKE: [u8; 3] = [150, 84, 80];
const CLOUDS: [(f32, f32, f32, [u8; 3]); 8] = [
    (22.0, 88.0, 1.0, MIST), (20.0, 60.0, 1.0, MIST), (34.0, 24.0, 1.0, MIST), (70.0, 20.0, 0.8, MIST),
    (212.0, 196.0, 1.0, SMOKE), (190.0, 214.0, 1.0, SMOKE), (218.0, 168.0, 0.8, SMOKE), (160.0, 218.0, 0.8, SMOKE),
];
/// The marked round places: a model, how many files it has and which one, where, its turn, size and colour.
type Place = (&'static str, u32, u32, f32, f32, f32, f32, [u8; 3]);
const PLACES: [Place; 14] = [
    ("wcav_merccampslab", 1, 0, 960.0, 764.0, 0.0, 1.2, PLAIN),
    ("heaven_floatingtree", 6, 1, 960.0, 764.0, 0.0, 0.8, PLAIN),
    ("heaven_captureslab", 1, 0, 57.0, 422.0, 0.0, 0.9, PLAIN),
    ("heaven_floatingtree", 6, 3, 935.0, 850.0, 0.0, 1.0, PLAIN),
    ("wcav_merccampslab", 1, 0, 950.0, 952.0, 0.0, 0.9, PLAIN),
    ("kingscrest_altarofswords", 2, 0, 950.0, 952.0, 0.0, 1.6, PLAIN),
    ("wcav_merccampslab", 1, 0, 90.0, 208.0, 0.0, 1.2, [150, 120, 120]),
    ("hell_brokenstatue", 1, 0, 90.0, 208.0, 0.0, 0.6, PLAIN),
    ("hell_captureslab", 1, 0, 955.0, 500.0, 0.0, 1.0, PLAIN),
    ("kingscrest_altarofswords", 2, 1, 955.0, 500.0, 0.0, 1.6, PLAIN),
    ("hell_captureslab", 1, 0, 120.0, 22.0, 0.0, 0.8, PLAIN),
    ("kingscrest_ravenstatue", 4, 0, 100.0, 70.0, 0.0, 2.0, PLAIN),
    ("heaven_statue", 4, 1, 36.0, 806.0, 2.4, 0.8, PLAIN),
    ("hell_junglekit", 43, 0, 962.0, 92.0, 5.5, 1.0, PLAIN),
];

pub(super) fn near_a_building([x, y]: P) -> bool {
    let near = |[a, b]: P, r: f32| (x - a).hypot(y - b) < r;
    CORE_AT.iter().any(|p| near(*p, 8.0))
        || FOUNTAIN_AT.iter().any(|p| near(*p, 6.0))
        || TOWNS.iter().any(|t| near(t.hall, 5.5) || near(t.gate, 5.0) || near(t.well, 3.5) || t.towers().iter().any(|p| near(*p, 3.0)))
}
/// Cells to the straight way between a base's fountain and its core.
pub(super) fn to_the_fountain(p: P) -> f32 {
    let ways = [0, 1].map(|t| [FOUNTAIN_AT[t], CORE_AT[t]].map(|[x, y]| [x, y, 0.0]).to_vec());
    from_lines(&ways, p)
}
/// The places of the halls that stand in the lanes: the lane goes around them.
pub(super) fn halls() -> impl Iterator<Item = P> { TOWNS.iter().map(|t| t.hall) }

pub fn grow(land: &Land) -> Vec<Thing> {
    let mut garden = Garden { land, out: Vec::new() };
    garden.places();
    garden.walls();
    garden.air();
    garden.stairs();
    garden.bases();
    garden.banks();
    garden.meadows();
    garden.hills();
    garden.woods();
    garden.out
}

fn kinds(things: &[Thing]) -> Vec<(&str, u32)> {
    let mut all: Vec<(&str, u32)> = things.iter().map(|t| (t.kind.as_str(), t.of)).collect();
    all.sort();
    all.dedup();
    all
}
fn id(kind: &str) -> String { format!("TankRiver_{kind}") }
/// The models under names of our own, as the game's maps list theirs (`DoodadAutoData.xml` in Dragon Shire): the file without its number, and how many there are.
pub fn models(things: &[Thing]) -> String {
    let one = |(kind, of): &(&str, u32)| {
        let folder = if kind.starts_with("storm_building") { "Buildings" } else { "Doodads" };
        let many = if *of > 1 { format!("        <VariationCount value=\"{of}\"/>\r\n") } else { String::new() };
        format!("    <CModel id=\"{}\">\r\n        <Model value=\"Assets\\{folder}\\{kind}\\{kind}.m3\"/>\r\n{many}    </CModel>\r\n", id(kind))
    };
    catalog(kinds(things).iter().map(one).collect())
}
pub fn actors(things: &[Thing]) -> String {
    let one = |(kind, _): &(&str, u32)| {
        format!(
            "    <CActorDoodad id=\"{}\">\r\n        <RandomScaleRange value=\"1.000000,1.000000\"/>\r\n        <EditorFlags index=\"NoAutoRotate\" value=\"1\"/>\r\n    \
             </CActorDoodad>\r\n",
            id(kind)
        )
    };
    catalog(kinds(things).iter().map(one).collect())
}

const ORDER: u8 = 11; // libCore_gv_cOMPUTER_TeamOrder
const CHAOS: u8 = 12; // libCore_gv_cOMPUTER_TeamChaos
const CORES: [u32; 2] = [101, 102];
/// The numbers of the regions and points in the script.
const BASE_REGION: [u32; 2] = [1, 2];
const TOWN_REGION: u32 = 10;
/// The numbers of the players' start points (`arena::START`), and of the lanes' points.
const START: u32 = 3;
const WAY: u32 = 1000;

const CORE_AT: [P; 2] = [[61.0, 73.0], [176.0, 177.0]];
const FOUNTAIN_AT: [P; 2] = [[43.0, 55.0], [198.0, 187.0]];
/// A thing's `Rotation` is where it looks plus a quarter.
fn looks(x: f32, y: f32) -> f32 { (y.atan2(x) + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU) }

/// A town: the hall, its gate across the lane with a tower at each side, a well. The gate's name says how it stands and which side nobody sees through
/// (`CUnit` `TownGateL3...`: "Horizontal", "Vertical", "BRUL" for one from the top left to the bottom right).
struct Town { team: usize, lane: usize, level: u32, hall: P, gate: P, across: &'static str, well: P }
const TOWNS: [Town; 12] = [
    Town { team: 0, lane: 0, level: 3, hall: [55.0, 87.0], gate: [55.0, 96.0], across: "Horizontal", well: [47.5, 89.5] },
    Town { team: 0, lane: 1, level: 3, hall: [70.0, 81.0], gate: [78.0, 88.0], across: "BRUL", well: [66.5, 89.5] },
    Town { team: 0, lane: 2, level: 3, hall: [75.0, 60.0], gate: [84.0, 59.0], across: "Vertical", well: [78.5, 68.5] },
    Town { team: 0, lane: 0, level: 2, hall: [56.0, 121.0], gate: [58.0, 130.0], across: "Horizontal", well: [62.5, 122.5] },
    Town { team: 0, lane: 1, level: 2, hall: [97.0, 108.0], gate: [104.0, 115.0], across: "BRUL", well: [103.5, 105.5] },
    Town { team: 0, lane: 2, level: 2, hall: [113.0, 57.0], gate: [122.0, 57.0], across: "Vertical", well: [113.5, 63.5] },
    Town { team: 1, lane: 0, level: 3, hall: [153.0, 187.0], gate: [144.0, 187.0], across: "Vertical", well: [151.5, 179.5] },
    Town { team: 1, lane: 1, level: 3, hall: [161.0, 170.0], gate: [154.0, 163.0], across: "BRUL", well: [167.5, 164.5] },
    Town { team: 1, lane: 2, level: 3, hall: [179.0, 162.0], gate: [179.0, 153.0], across: "Horizontal", well: [186.5, 160.5] },
    Town { team: 1, lane: 0, level: 2, hall: [125.0, 187.0], gate: [116.0, 187.0], across: "Vertical", well: [125.5, 180.5] },
    Town { team: 1, lane: 1, level: 2, hall: [140.0, 150.0], gate: [133.0, 143.0], across: "BRUL", well: [133.5, 152.5] },
    Town { team: 1, lane: 2, level: 2, hall: [181.0, 122.0], gate: [182.0, 113.0], across: "Horizontal", well: [174.5, 121.5] },
];
impl Town {
    fn towers(&self) -> [P; 2] {
        let [x, y] = self.gate;
        match self.across {
            "Horizontal" => [[x - 4.0, y], [x + 4.0, y]],
            "Vertical" => [[x, y - 4.0], [x, y + 4.0]],
            _ => [[x - 3.0, y + 3.0], [x + 3.0, y - 3.0]],
        }
    }
    fn gate_kind(&self) -> String {
        let blind = match (self.across, self.team) {
            ("Horizontal", 0) => "Bot",
            ("Horizontal", _) => "Top",
            ("Vertical", 0) => "Left",
            ("Vertical", _) => "Right",
            (_, 0) => "BL",
            _ => "TR",
        };
        format!("TownGateL{}{}{blind}VisionBlocked", self.level, self.across)
    }
    /// Left, bottom, right, top of everything it consists of.
    fn quad(&self) -> [f32; 4] {
        let [a, b] = self.towers();
        [self.hall, a, b, self.well].iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |q, p| {
            [q[0].min(p[0] - 1.0), q[1].min(p[1] - 1.0), q[2].max(p[0] + 1.0), q[3].max(p[1] + 1.0)]
        })
    }
}
pub(super) fn start_of(slot: usize) -> P {
    let ([x, y], turn) = (FOUNTAIN_AT[slot / 5], (slot % 5) as f32 * std::f32::consts::TAU / 5.0);
    [x + turn.cos() * 3.0, y + turn.sin() * 3.0]
}
/// The points the minions follow, from one core to the other: the lane's bends, beside the halls that stand in it. The second and the last but one are where the
/// waves appear (`libGame_gf_MinionSpawnWave`): between the core and the first hall.
fn way(lane: usize) -> Vec<P> {
    let mut bends: Vec<P> = LANES[lane].iter().map(|d| at(d[0], d[1])).collect();
    let last = bends.len() - 1;
    for (end, core) in [(0, CORE_AT[0]), (last, CORE_AT[1])] {
        let hall = TOWNS.iter().find(|t| t.lane == lane && t.level == 3 && t.team == usize::from(end > 0)).unwrap().hall;
        bends[end] = [(core[0] + hall[0]) / 2.0, (core[1] + hall[1]) / 2.0];
    }
    let along: Vec<P> = (0..=last).map(|i| { let (a, b) = (bends[i.saturating_sub(1)], bends[(i + 1).min(last)]); [b[0] - a[0], b[1] - a[1]] }).collect();
    for (p, d) in bends.iter_mut().zip(along).take(last).skip(1) {
        for [x, y] in halls() {
            let (dx, dy) = (p[0] - x, p[1] - y);
            if dx.hypot(dy) > 4.5 { continue }
            // To the side of the hall it already is on.
            let across = [-d[1] / d[0].hypot(d[1]), d[0] / d[0].hypot(d[1])];
            let side = if dx * across[0] + dy * across[1] < 0.0 { -4.8 } else { 4.8 };
            *p = [x + across[0] * side, y + across[1] * side];
        }
    }
    [vec![CORE_AT[0]], bends, vec![CORE_AT[1]]].concat()
}

pub fn objects(land: &Land, things: &[Thing]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<PlacedObjects Version=\"27\">\r\n");
    let mut next = 200;
    let mut unit = |id: Option<u32>, kind: &str, team: usize, [x, y]: P, turn: f32| {
        let id = id.unwrap_or_else(|| { next += 1; next });
        let _ = write!(
            out,
            "    <ObjectUnit Id=\"{id}\" Position=\"{x},{y},0\" Rotation=\"{turn}\" Scale=\"1,1,1\" UnitType=\"{kind}\" Player=\"{}\">\r\n        \
             <Flag Index=\"ForcePlacement\" Value=\"1\"/>\r\n    </ObjectUnit>\r\n",
            [ORDER, CHAOS][team]
        );
    };
    for team in 0..2 {
        let to = if team == 0 { looks(1.0, 1.0) } else { looks(-1.0, -1.0) };
        unit(Some(CORES[team]), "KingsCore", team, CORE_AT[team], to);
        unit(Some(103 + team as u32), "HallOfStormsLocationUnit", team, FOUNTAIN_AT[team], to);
    }
    for town in TOWNS.iter().filter(|_| !land.plain) {
        let out = looks(town.gate[0] - town.hall[0], town.gate[1] - town.hall[1]);
        unit(None, &format!("TownTownHallL{}", town.level), town.team, town.hall, out);
        unit(None, &town.gate_kind(), town.team, town.gate, out);
        town.towers().iter().for_each(|p| unit(None, &format!("TownCannonTowerL{}", town.level), town.team, *p, out));
        unit(None, &format!("TownMoonwellL{}", town.level), town.team, town.well, out);
    }
    let mut point = |id: u32, kind: &str, name: String, [x, y]: P, turn: f32| {
        let _ = write!(
            out,
            "    <ObjectPoint Id=\"{id}\" Position=\"{x},{y},0\" Rotation=\"{turn}\" Scale=\"1,1,1\" Type=\"{kind}\" Name=\"{name}\" Color=\"0,0,0,0\">\r\n        \
             <Flag Index=\"PointHidden\" Value=\"1\"/>\r\n    </ObjectPoint>\r\n"
        );
    };
    for slot in 0..10 {
        let to = if slot < 5 { looks(1.0, 1.0) } else { looks(-1.0, -1.0) };
        point(START + slot as u32, "StartLoc", format!("Start {}", slot + 1), start_of(slot), to);
    }
    for lane in 0..3 {
        way(lane).iter().enumerate().for_each(|(i, p)| point(WAY + (lane * 100 + i) as u32, "Normal", format!("Lane {} {}", lane + 1, i + 1), *p, 0.0));
    }
    for (i, t) in things.iter().enumerate() {
        let [x, y] = t.place;
        let _ = write!(
            out,
            "    <ObjectDoodad Id=\"{}\" Variation=\"{}\" Position=\"{x:.3},{y:.3},{:.3}\" Rotation=\"{:.4}\" Scale=\"{size:.3},{size:.3},{size:.3}\" Type=\"{}\" TintColor=\"{},{},{}\">\r\n        \
             <Flag Index=\"HeightAbsolute\" Value=\"1\"/>\r\n        <Flag Index=\"ForcePlacement\" Value=\"1\"/>\r\n    </ObjectDoodad>\r\n",
            2000 + i,
            t.which,
            land.height(t.place) + t.up,
            t.turn,
            id(&t.kind),
            t.tint[0],
            t.tint[1],
            t.tint[2],
            size = t.size,
        );
    }
    out + "</PlacedObjects>\r\n"
}

pub fn regions(land: &Land) -> String {
    let one = |id: u32, name: &str, q: [f32; 4]| {
        format!(
            "    <region id=\"{id}\">\r\n        <name value=\"{name}\"/>\r\n        <shape type=\"rect\">\r\n            <quad value=\"{},{},{},{}\"/>\r\n        \
             </shape>\r\n    </region>\r\n",
            q[0], q[1], q[2], q[3]
        )
    };
    let mut all = one(BASE_REGION[0], "Order base", [32.0, 47.0, 85.0, 97.0]) + &one(BASE_REGION[1], "Chaos base", [143.0, 153.0, 208.0, 201.0]);
    if !land.plain {
        TOWNS.iter().enumerate().for_each(|(i, t)| all += &one(TOWN_REGION + i as u32, &format!("Town {}", i + 1), t.quad()));
    }
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Regions>\r\n{all}</Regions>\r\n")
}

/// As `arena`'s, and the towns and lanes told to the game's library in the way its own maps do it (`gt_HookupLaneData`, `gt_HookupTownData`): the library finds a
/// town's buildings by its region (`libGame_gt_InitializeTownSystem`).
pub fn script(land: &Land) -> String {
    const LIBRARIES: [(&str, &str); 10] = [
        ("NativeLib", "Ntve"), ("HeroesLib", "Core"), ("GameLib", "Game"), ("MapMechanicsLib", "MapM"), ("AILib", "AIAI"), ("UILib", "UIUI"),
        ("StartingExperienceLib", "StEx"), ("SoundLib", "Sond"), ("GameDataHelperLib", "GDHL"), ("SupportLib", "Sprt"),
    ];
    let includes: String = LIBRARIES.iter().map(|(file, _)| format!("include \"TriggerLibs/{file}\"\r\n")).collect();
    let begin: String = LIBRARIES.iter().map(|(_, short)| format!("    lib{short}_InitLib();\r\n")).collect();
    let (mut lanes, mut towns) = (String::new(), String::new());
    if !land.plain {
        for (i, preset) in ["Top", "Middle", "Bottom"].iter().enumerate() {
            let lane = format!("    libGame_gv_laneData[{}]", i + 1);
            let points = way(i).len();
            let _ = write!(
                lanes,
                "{lane}.lv_laneNamePreset = libGame_ge_LaneNamePresets_{preset};\n{lane}.lv_orderStructures[1] = UnitFromId({});\n\
                 {lane}.lv_chaosStructures[1] = UnitFromId({});\n{lane}.lv_structureCount = 1;\n{lane}.lv_waypointCount = {points};\n",
                CORES[0], CORES[1]
            );
            (0..points).for_each(|k| { let _ = writeln!(lanes, "{lane}.lv_waypoints[{}] = PointFromId({});", k + 1, WAY as usize + i * 100 + k); });
        }
        let _ = writeln!(lanes, "    libGame_gv_laneCount = 3;");
        for (i, t) in TOWNS.iter().enumerate() {
            let town = format!("    libGame_gv_townTownData[{}]", i + 1);
            let _ = write!(
                towns,
                "{town}.lv_lane = {};\n{town}.lv_owner = libCore_gv_cOMPUTER_Team{};\n{town}.lv_townRegion = RegionFromId({});\n{town}.lv_makesCoreVulnerableWhenKilled = {};\n",
                t.lane + 1, ["Order", "Chaos"][t.team], TOWN_REGION + i as u32, t.level == 3
            );
        }
        let _ = writeln!(towns, "    libGame_gv_townTownCount = {};", TOWNS.len());
    }
    let [order_base, chaos_base] = BASE_REGION;
    let [order_core, chaos_core] = CORES;
    let with_towns = !land.plain;
    let body = format!(
        r#"
trigger River_Begin;
trigger River_NoCountdown;
revealer[11] TankField_sees;

bool River_NoCountdown_Func (bool testConds, bool runActions) {{
    return true;
}}

void River_Lanes () {{
{lanes}}}

void River_Towns () {{
{towns}}}

bool River_Begin_Func (bool testConds, bool runActions) {{
    int lv_player;
    if (!runActions) {{
        return true;
    }}

    for (lv_player = 1; lv_player <= 10; lv_player += 1) {{
        VisRevealerCreate(lv_player, RegionEntireMap());
        TankField_sees[lv_player] = VisRevealerLastCreated();
    }}
    River_Lanes();
    River_Towns();
    libCore_gv_sYSGameMode = libCore_ge_GameModes_Sandbox;
    libCore_gv_sYSTowns = {with_towns};
    libCore_gv_sYSMinionAI = true;
    libCore_gv_sYSTowerAI = true;
    libCore_gv_sYSMinionSpawningOn = {with_towns};
    libCore_gv_mAPMapImage = "{PICTURE}";
    libCore_gv_mAPOrderBaseRegion = RegionFromId({order_base});
    libCore_gv_mAPChaosBaseRegion = RegionFromId({chaos_base});
    libGame_gv_teams[libGame_gv_teamOrderIndex_C].lv_core = UnitFromId({order_core});
    libGame_gv_teams[libGame_gv_teamChaosIndex_C].lv_core = UnitFromId({chaos_core});
    libCore_gv_bALOpenTheGatesDelay = 1.0;
    libGame_gv_announceCountdownCallback = River_NoCountdown;
    TriggerExecute(libCore_gt_InitializeStormMod, true, false);
    return true;
}}

{FOR_THE_EDITOR}
{SCRIPT}
{SCENE}
void InitMap () {{
{begin}    River_NoCountdown = TriggerCreate("River_NoCountdown_Func");
    River_Begin = TriggerCreate("River_Begin_Func");
    TriggerAddEventMapInit(River_Begin);
}}
"#
    );
    includes + &body.replace("\r\n", "\n").replace('\n', "\r\n")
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
