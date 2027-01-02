//! Kinds that have a direction in the game's data. A gate or a wall is not turned: there is a unit of its own for every direction, with its own
//! ground (`CUnit.Facing`, `CUnit.Footprint`): TownGateL2Vertical, TownWallRadial7L3. To turn or mirror one is to take its brother that lies as
//! the turned one would.
//!
//! What a brother's facing says about how it lies is not the same everywhere: a gate lies across it, a wall a little askew (its 24 steps begin
//! at 7.5 degrees). So it is not assumed but found from the grounds themselves: `Family::skew`. Checked with the data of build 98785
//! (tests/kinds.rs): all 8 gates with a blind side and all 24 walls meet the mirrored ground's brother.
use crate::place::{Angle, At, Fixed, Symmetry, ONE};
use std::collections::{BTreeSet, HashMap};

/// What the data says of a unit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kind {
    pub name: String,
    /// How a new one stands.
    pub facing: Angle,
    /// The middles of the cells its ground covers, from its own place, in half cells.
    pub ground: Vec<[i32; 2]>,
    /// It has a ground and stands on the cells: across and along in the middle of one (true) or between two. The engine moves it there itself.
    pub seat: Option<[bool; 2]>,
}
impl Kind {
    /// `facing`: the unit's field `Facing`. The engine turns a new unit by it from where the maker says, and the maker (tactics.rs) says 270:
    /// measured with gates, walls and forts. `area` (left, bottom, right, top; in cells) and `rows` (the upper one first) are the layer `Place` of
    /// its footprint. The area is about the cell the unit is in, or about its corner when the sides are even; a layer without one lies about
    /// the middle.
    pub fn new(name: &str, facing: f64, area: Option<[i32; 4]>, rows: &[String]) -> Self {
        let (wide, high) = (rows.iter().map(|row| row.chars().count()).max().unwrap_or(0) as i32, rows.len() as i32);
        let [left, _, _, top] = area.unwrap_or([-(wide / 2), -(high / 2), wide - wide / 2, high - high / 2]);
        let odd = [wide % 2 != 0, high % 2 != 0];
        let half = odd.map(|odd| i32::from(!odd));
        let cells = rows.iter().enumerate().flat_map(|(j, row)| row.chars().enumerate().filter(|c| c.1 != '.').map(move |(i, _)| [i as i32, j as i32]));
        let ground = cells.map(|[i, j]| [2 * (left + i) + half[0], 2 * (top - 1 - j) + half[1]]).collect();
        Self { name: name.to_owned(), facing: Angle::of(270.0 + facing), ground, seat: (wide > 0 && high > 0).then_some(odd) }
    }
}

#[derive(Clone)]
struct Family {
    /// By the angle.
    members: Vec<(Angle, String)>,
    /// How it lies is its `Facing` and this.
    skew: Angle,
    /// Both ends are the same: a gate one sees through from both sides. There is no brother for the other half of the turn.
    both_ends: bool,
}
#[derive(Clone, Default)]
pub struct Kinds {
    all: HashMap<String, Kind>,
    families: Vec<Family>,
    of: HashMap<String, usize>,
}

/// How the data writes a direction into a name: the line it lies along, and for a gate the side nobody sees through.
const LINES: [&str; 4] = ["Horizontal", "Vertical", "BLUR", "BRUL"];
const SIDES: [&str; 8] = ["Top", "Bot", "Left", "Right", "TL", "TR", "BL", "BR"];
const ROUND: &str = "Radial";

/// The name without its direction: the same for all brothers. None: it names none.
fn family(name: &str) -> Option<String> {
    // a belt carries one way only; there is none to the left and up, so the slanting ones do not go round with the straight ones
    if let Some(way) = crate::role::belt(name) {
        return Some(if way % 90.0 == 0.0 { "ConveyorBelt*" } else { "ConveyorBelt*|" }.to_owned());
    }
    if let Some(k) = name.find(ROUND).map(|k| k + ROUND.len()) {
        let digits = name[k..].bytes().take_while(u8::is_ascii_digit).count();
        return (digits > 0).then(|| format!("{}*{}", &name[..k], &name[k + digits..]));
    }
    let (k, line) = LINES.iter().filter_map(|line| Some((name.find(line)?, line))).min()?;
    let rest = &name[k + line.len()..];
    let side = SIDES.iter().find(|side| rest.starts_with(**side));
    Some(format!("{}{}{}", &name[..k], if side.is_some() { "*|" } else { "*" }, &rest[side.map_or(0, |side| side.len())..]))
}
/// A ground wherever it lies: the grounds of brothers are not drawn about the same middle.
fn shape(ground: impl Iterator<Item = [i32; 2]>) -> BTreeSet<[i32; 2]> {
    let all: Vec<_> = ground.collect();
    let least = [0, 1].map(|k| all.iter().map(|c| c[k]).min().unwrap_or(0));
    all.iter().map(|c| [c[0] - least[0], c[1] - least[1]]).collect()
}
fn mirrored(by: Symmetry, [x, y]: [i32; 2]) -> [i32; 2] {
    match by {
        Symmetry::None => [x, y],
        Symmetry::Turn => [-x, -y],
        Symmetry::LeftRight => [-x, y],
        Symmetry::UpDown => [x, -y],
        Symmetry::Rising => [y, x],
        Symmetry::Falling => [-y, -x],
    }
}
const DEGREE: i32 = ONE;
const HALF: i32 = 180 * ONE;

impl Family {
    fn new(mut members: Vec<(Angle, String)>, all: &HashMap<String, Kind>) -> Self {
        members.sort_by_key(|m| m.0.raw());
        let across = |a: Angle| a.turned(Angle::whole(HALF));
        let both_ends = !members.iter().any(|a| members.iter().any(|b| across(a.0).to(b.0) < DEGREE));
        // A mirror about the angle m makes r + k to m - (r + k), so the brother's r' = m - r - 2k. Every brother whose ground is the mirrored
        // ground of another one names a 2k; the one most of them name is it.
        let grounds: Vec<_> = members.iter().map(|m| shape(all[&m.1].ground.iter().copied())).collect();
        let mut named: HashMap<i32, usize> = HashMap::new();
        for by in Symmetry::ALL {
            let Some(about) = by.mirrors_about() else { continue };
            for (a, _) in members.iter().zip(&grounds).filter(|m| !m.1.is_empty()) {
                let ground = shape(all[&a.1].ground.iter().map(|c| mirrored(by, *c)));
                for (b, _) in members.iter().zip(&grounds).filter(|m| *m.1 == ground) {
                    let twice = about.raw() - a.0.raw() - b.0.raw();
                    let period = if both_ends { 180 } else { 360 };
                    *named.entry((twice + DEGREE / 2).div_euclid(DEGREE).rem_euclid(period)).or_default() += 1;
                }
            }
        }
        let twice = named.into_iter().max_by_key(|n| (n.1, std::cmp::Reverse(n.0))).map_or(0, |n| n.0);
        Self { members, skew: Angle::whole(twice * DEGREE / 2), both_ends }
    }
    /// The brother that has this `Facing`, or comes nearest; and by how much it is off.
    fn nearest(&self, facing: Angle) -> (&(Angle, String), i32) {
        let off = |a: Angle| {
            let d = a.to(facing);
            if self.both_ends { d.min(HALF - d) } else { d }
        };
        self.members.iter().map(|m| (m, off(m.0))).min_by_key(|m| m.1).expect("a family has members")
    }
}
impl Kinds {
    pub fn new(all: impl IntoIterator<Item = Kind>) -> Self {
        let mut all: HashMap<String, Kind> = all.into_iter().map(|kind| (kind.name.clone(), kind)).collect();
        // a map without the set of the belts gets it with the first of them: which are brothers is known before
        for (name, way) in crate::role::MECHANICS.iter().filter_map(|one| Some((one.0, crate::role::belt(one.0)?))) {
            all.entry(name.to_owned()).or_insert_with(|| Kind { name: name.to_owned(), ..Kind::default() }).facing = Angle::of(way);
        }
        let mut families: HashMap<String, Vec<(Angle, String)>> = HashMap::new();
        for kind in all.values() {
            if let Some(family) = family(&kind.name) {
                families.entry(family).or_default().push((kind.facing, kind.name.clone()));
            }
        }
        let mut names: Vec<_> = families.into_iter().filter(|f| f.1.len() > 1).collect();
        names.sort_by(|a, b| a.0.cmp(&b.0));
        let families: Vec<Family> = names.into_iter().map(|f| Family::new(f.1, &all)).collect();
        let of = families.iter().enumerate().flat_map(|(k, f)| f.members.iter().map(move |m| (m.1.clone(), k))).collect();
        Self { all, families, of }
    }
    /// Whether a name says a direction: what it is brother to cannot be known from it alone.
    pub fn names_a_direction(name: &str) -> bool {
        family(name).is_some()
    }
    pub fn get(&self, name: &str) -> Option<&Kind> {
        self.all.get(name)
    }
    pub fn all(&self) -> impl Iterator<Item = &Kind> {
        self.all.values()
    }
    /// The directions there are of this kind, by the angle; none: it turns freely.
    pub fn brothers(&self, name: &str) -> impl Iterator<Item = (Angle, &str)> {
        self.of.get(name).into_iter().flat_map(|k| self.families[*k].members.iter().map(|m| (m.0, m.1.as_str())))
    }
    fn taken(&self, name: &str, facing: Angle) -> (String, Angle) {
        match self.of.get(name) {
            Some(k) => {
                let ((angle, name), _) = self.families[*k].nearest(facing);
                (name.clone(), *angle)
            }
            None => (name.to_owned(), facing),
        }
    }
    /// The kind and the facing it has after a turn. A kind with brothers stands in one of their directions only.
    pub fn turned(&self, name: &str, facing: Angle, by: Angle) -> (String, Angle) {
        self.taken(name, facing.turned(by))
    }
    pub fn mirrored(&self, name: &str, facing: Angle, by: Symmetry) -> (String, Angle) {
        let skew = self.of.get(name).map_or(Angle::default(), |k| self.families[*k].skew);
        self.taken(name, by.angle(facing.turned(skew)).turned(skew.back()))
    }
    /// Where it stands when it is put there.
    pub fn seat(&self, name: &str, at: At) -> At {
        let Some(seat) = self.all.get(name).and_then(|kind| kind.seat) else { return at };
        let on = |x: Fixed, middle: bool| Fixed(if middle { x.0.div_euclid(ONE) * ONE + ONE / 2 } else { (x.0 + ONE / 2).div_euclid(ONE) * ONE });
        At { x: on(at.x, seat[0]), y: on(at.y, seat[1]) }
    }
    /// Places side by side from one to about the other, none over the cells of another: a wall of what takes a ground. No ground, no row.
    pub fn row(&self, name: &str, from: At, to: At) -> Vec<At> {
        let Some(kind) = self.all.get(name).filter(|kind| !kind.ground.is_empty()) else { return Vec::new() };
        let size = [0, 1].map(|k| {
            let sides = || kind.ground.iter().map(|cell| cell[k]);
            ((sides().max().unwrap_or(0) - sides().min().unwrap_or(0)) / 2 + 1) * ONE
        });
        let from = self.seat(name, from);
        let way = to.minus(from);
        let (way, from) = ([way.x.0, way.y.0], [from.x.0, from.y.0]);
        let count = [0, 1].map(|k| (way[k].abs() + size[k] / 2) / size[k]);
        // the side that needs more of them is walked in whole steps, the other one follows
        let main = usize::from(count[1] > count[0]);
        let most = count[main];
        (0..=most)
            .map(|n| {
                let mut at = from;
                at[main] += n * size[main] * way[main].signum();
                at[1 - main] += (i64::from(way[1 - main]) * i64::from(n) / i64::from(most.max(1))) as i32;
                self.seat(name, At { x: Fixed(at[0]), y: Fixed(at[1]) })
            })
            .collect()
    }
    /// The smallest turn by whole `step`s after which each of them can stand; none up to a half turn: a half turn.
    pub fn step<'a>(&self, names: impl Iterator<Item = &'a str> + Clone, step: Angle) -> Angle {
        let fits = |by: &Angle| names.clone().all(|name| self.brothers(name).all(|brother| self.off(name, brother.0.turned(*by)) < 1.0));
        (1..=HALF / step.raw().max(DEGREE)).map(|k| Angle::whole(k * step.raw().max(DEGREE))).find(fits).unwrap_or(Angle::whole(HALF))
    }
    /// How far the kind's own directions are from a turn: 0 for one that turns freely.
    pub fn off(&self, name: &str, facing: Angle) -> f64 {
        self.of.get(name).map_or(0.0, |k| f64::from(self.families[*k].nearest(facing).1) / f64::from(ONE))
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
