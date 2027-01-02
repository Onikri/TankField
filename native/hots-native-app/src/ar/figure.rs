//! What one draws over the match: a figure is its kind, its look and its points; a point can go with a unit. From them come the holograms of
//! the engine (hots_play::play::ar), the words the client writes beside them, the text a scenario keeps and the marks a room sends.
use super::Layer;
use crate::egui::Color32;
use hots_play::play::ar::{Form, Ground, Pattern, Place, Shape};
use hots_room::wire::{self, fixed, real, Board, Fixed, BOARD};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::TAU;

/// The numbers go into rooms and files: a new kind goes to the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Arrow,
    Circle,
    Arc,
    Brush,
    Way,
    Tracer,
    Box,
    Polygon,
    Slice,
    Dome,
    Ruler,
    Reach,
    Number,
    Text,
    Cross,
    Halo,
}
pub const KINDS: [Kind; 16] = [Kind::Arrow, Kind::Circle, Kind::Arc, Kind::Brush, Kind::Way, Kind::Tracer, Kind::Box, Kind::Polygon, Kind::Slice, Kind::Dome, Kind::Ruler, Kind::Reach, Kind::Number, Kind::Text, Kind::Cross, Kind::Halo];
impl Kind {
    /// It is set by single clicks until the last one is said to be the last.
    pub fn by_clicks(self) -> bool {
        matches!(self, Self::Way | Self::Polygon)
    }
    /// One click is all of it.
    pub fn is_one_point(self) -> bool {
        matches!(self, Self::Number | Self::Text | Self::Cross | Self::Halo | Self::Reach)
    }
    pub fn has_inside(self) -> bool {
        matches!(self, Self::Circle | Self::Box | Self::Polygon | Self::Slice | Self::Dome | Self::Reach)
    }
    pub fn can_stand(self) -> bool {
        matches!(self, Self::Circle | Self::Box | Self::Polygon | Self::Slice)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub at: [f32; 2],
    /// The unit it goes with; 0: none.
    #[serde(default)]
    pub unit: u32,
}
impl Point {
    pub fn place(self, height: f32) -> Place {
        if self.unit == 0 { Place::over(self.at, height) } else { Place::unit(self.unit, height) }
    }
}
/// The numbers of COLORS, FILLS, LINES and WIDTHS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub color: u8,
    pub fill: u8,
    pub line: u8,
    pub width: u8,
    /// Its sides stand up as walls of light.
    pub walls: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self { color: 0, fill: 1, line: 0, width: 1, walls: false }
    }
}
/// The first four are the older marks' colours, by the same numbers.
pub const COLORS: [(Color32, &str); 7] = [
    (Color32::from_rgb(64, 156, 255), "Синий"),
    (Color32::from_rgb(255, 84, 76), "Красный"),
    (Color32::from_rgb(255, 196, 64), "Золотой"),
    (Color32::from_rgb(244, 248, 255), "Белый"),
    (Color32::from_rgb(70, 224, 148), "Зелёный"),
    (Color32::from_rgb(186, 118, 255), "Фиолетовый"),
    (Color32::from_rgb(60, 224, 236), "Бирюзовый"),
];
pub const FILLS: [&str; 7] = ["Без заливки", "Сплошная", "Штриховка", "Перекрёстная штриховка", "Сетка", "Точки", "Бегущая штриховка"];
pub const LINES: [&str; 3] = ["Сплошная линия", "Штрихи", "Бегущие штрихи"];
pub const WIDTHS: [(f32, &str); 3] = [(0.07, "Тонкая"), (0.13, "Средняя"), (0.24, "Толстая")];

pub fn rgba(color: Color32) -> [f32; 4] {
    [f32::from(color.r()) / 255.0, f32::from(color.g()) / 255.0, f32::from(color.b()) / 255.0, 1.0]
}
impl Style {
    pub fn color(self) -> Color32 {
        COLORS[usize::from(self.color) % COLORS.len()].0
    }
    pub fn dress(self, shape: Shape) -> Shape {
        let shape = shape.width(WIDTHS[usize::from(self.width) % 3].0);
        match self.line {
            1 => shape.dashes(0.55, 0.35, 0.0),
            2 => shape.dashes(0.55, 0.35, 1.4),
            _ => shape,
        }
    }
    fn filled(self, shape: Shape) -> Shape {
        let (alpha, pattern) = match self.fill {
            0 => (0.0, Pattern::None),
            1 => (0.2, Pattern::None),
            2 => (0.34, Pattern::Hatch),
            3 => (0.32, Pattern::Cross),
            4 => (0.32, Pattern::Grid),
            5 => (0.42, Pattern::Dots),
            _ => (0.34, Pattern::Moving),
        };
        self.dress(shape).fill(alpha, pattern)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Figure {
    pub kind: Kind,
    pub style: Style,
    pub points: Vec<Point>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Of Kind::Reach: how far its rings lie from the middle, and what each says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rings: Vec<(f32, String)>,
}

/// Where the units stand that the points go with.
pub type Units = HashMap<u32, [f32; 2]>;
pub fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
/// A length as it is written beside a line.
pub fn told(length: f32) -> String {
    format!("{length:.1}").replace('.', ",")
}
/// The height of what stands over the ground: a hero's chest.
const CHEST: f32 = 1.1;
pub fn half_of(from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0]
}
/// The corners of a rectangle with this diagonal that stands straight in the picture of a camera turned by `yaw`.
pub fn corners(from: [f32; 2], to: [f32; 2], yaw: f32) -> [[f32; 2]; 4] {
    let (sin, cos) = yaw.sin_cos();
    let (x, y) = (to[0] - from[0], to[1] - from[1]);
    let across = x * cos + y * sin;
    let side = [cos * across, sin * across];
    [from, [from[0] + side[0], from[1] + side[1]], to, [to[0] - side[0], to[1] - side[1]]]
}
/// A bent way from one place to the other: a quarter of its length aside.
fn bow(from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
    let (x, y) = (to[0] - from[0], to[1] - from[1]);
    let middle = half_of(from, to);
    let over = [middle[0] - y * 0.5, middle[1] + x * 0.5]; // the curve goes half as far as its handle
    (0..=20).map(|k| k as f32 / 20.0).map(|t| std::array::from_fn(|k| from[k] * (1.0 - t).powi(2) + 2.0 * over[k] * t * (1.0 - t) + to[k] * t * t)).collect()
}

impl Figure {
    pub fn new(kind: Kind, style: Style, points: Vec<Point>) -> Self {
        Self { kind, style, points, ..Self::default() }
    }
    /// Its points as they lie now; none: one of its units is not there.
    pub fn places(&self, units: &Units) -> Option<Vec<[f32; 2]>> {
        self.points.iter().map(|point| if point.unit == 0 { Some(point.at) } else { units.get(&point.unit).copied() }).collect()
    }
    pub fn is_whole(&self) -> bool {
        let least = match self.kind {
            kind if kind.is_one_point() => 1,
            Kind::Polygon => 3,
            Kind::Box => 4,
            _ => 2,
        };
        let long = |all: &[Point]| all.windows(2).map(|two| far(two[0].at, two[1].at)).sum::<f32>();
        self.points.len() >= least && (least == 1 || long(&self.points) > 0.4) && (self.kind != Kind::Text || !self.text.trim().is_empty())
    }
    /// The holograms, and the words with their places. `shown`: how much of it is there.
    pub fn put(&self, layer: &mut Layer, units: &Units, shown: f32) {
        let Some(at) = self.places(units) else { return };
        let (Some(first), Some(last)) = (at.first().copied(), at.last().copied()) else { return };
        let (color, style) = (rgba(self.style.color()), self.style);
        let mut add = |shape: Shape| layer.shapes.push(shape.shown(shown));
        let ground = |list: &[[f32; 2]]| list.iter().map(|at| Place::ground(*at)).collect::<Vec<_>>();
        let head = 0.75 + 2.2 * WIDTHS[usize::from(style.width) % 3].0;
        let ring = |place: Place, radius: f32| Form::Ring { at: place, radius, from: 0.0, sweep: TAU };
        let mut words: Vec<(Place, String, bool)> = Vec::new();
        // only begun, and the pointer is somewhere else: there is no other end yet
        if self.points.len() < 2 && !self.kind.is_one_point() {
            return add(Shape::new(ring(self.points[0].place(0.0), 0.3), color).fill(0.7, Pattern::None).width(0.05));
        }
        match self.kind {
            Kind::Arrow => add(style.dress(Shape::new(Form::Way { points: self.points.iter().map(|point| point.place(0.0)).collect(), head }, color))),
            Kind::Arc => add(style.dress(Shape::new(Form::Way { points: ground(&bow(first, last)), head }, color))),
            Kind::Way => add(style.dress(Shape::new(Form::Way { points: self.points.iter().map(|point| point.place(0.0)).collect(), head }, color))),
            Kind::Brush => add(style.dress(Shape::new(Form::Way { points: ground(&at), head: 0.0 }, color))),
            Kind::Tracer => {
                add(style.dress(Shape::new(Form::Line { from: self.points[0].place(CHEST), to: self.points[1].place(CHEST), arch: 0.0 }, color)));
                self.points.iter().take(2).for_each(|point| add(Shape::new(ring(point.place(0.0), 0.75), color).width(0.07)));
                words.push((Place::over(half_of(first, last), CHEST + 0.4), told(far(first, last)), true));
            }
            Kind::Ruler => {
                add(Shape::new(Form::Ruler { from: self.points[0].place(0.0), to: self.points[1].place(0.0) }, color).width(WIDTHS[usize::from(style.width) % 3].0 * 0.8));
                self.points.iter().take(2).for_each(|point| add(Shape::new(ring(point.place(0.0), 0.3), color).fill(0.7, Pattern::None).width(0.05)));
                words.push((Place::over(half_of(first, last), 0.3), told(far(first, last)), true));
            }
            Kind::Circle | Kind::Dome => {
                let radius = far(first, last);
                add(style.filled(Shape::new(ring(self.points[0].place(0.0), radius), color)));
                if self.kind == Kind::Dome {
                    add(Shape::new(Form::Dome { at: self.points[0].place(0.0), radius, height: radius * 0.75 }, color).fill(0.16, Pattern::Grid).width(0.05));
                } else if style.walls {
                    add(Shape::new(Form::Wall { at: self.points[0].place(0.0), radius, points: Vec::new(), height: 2.6 }, color).fill(0.35, Pattern::None));
                }
            }
            Kind::Box | Kind::Polygon | Kind::Slice => {
                let area = if self.kind == Kind::Slice {
                    let (radius, toward) = (far(first, last), (last[1] - first[1]).atan2(last[0] - first[0]));
                    add(style.filled(Shape::new(Form::Slice { at: self.points[0].place(0.0), radius, toward, half: SLICE }, color)));
                    let rim = (0..=12).map(|k| toward - SLICE + 2.0 * SLICE * k as f32 / 12.0).map(|turn| [first[0] + radius * turn.cos(), first[1] + radius * turn.sin()]);
                    std::iter::once(first).chain(rim).collect()
                } else {
                    if at.len() < 3 {
                        return add(style.dress(Shape::new(Form::Way { points: ground(&at), head: 0.0 }, color)));
                    }
                    add(style.filled(Shape::new(Form::Area { points: self.points.iter().map(|point| point.place(0.0)).collect() }, color)));
                    at.clone()
                };
                if style.walls {
                    let n = area.len() as f32;
                    let middle = [area.iter().map(|at| at[0]).sum::<f32>() / n, area.iter().map(|at| at[1]).sum::<f32>() / n];
                    let radius = area.iter().map(|at| far(*at, middle)).fold(0.0, f32::max);
                    add(Shape::new(Form::Wall { at: Place::ground(middle), radius, points: ground(&area), height: 2.6 }, color).fill(0.35, Pattern::None));
                }
            }
            Kind::Reach => {
                // sight goes far beyond the rest: it is an edge alone
                let is_sight = |ring: &(f32, String)| ring.1.starts_with("Обзор");
                let most = self.rings.iter().filter(|ring| !is_sight(ring)).map(|ring| ring.0).fold(0.0, f32::max);
                for (k, one) in self.rings.iter().enumerate() {
                    let (radius, name) = one;
                    let shape = Shape::new(ring(self.points[0].place(0.0), *radius), color);
                    add(if is_sight(one) { shape.width(0.06).dashes(0.4, 0.5, 0.0).glow(0.3) } else if *radius == most { style.filled(shape) } else { style.dress(shape).glow(0.4) });
                    // the names go around, so that they do not lie on each other
                    let turn = 0.9 + k as f32 * 0.55;
                    words.push((Place { at: [radius * turn.cos(), radius * turn.sin(), 0.2], ..self.points[0].place(0.0) }.or_at(first, self.points[0].unit), name.clone(), true));
                }
            }
            Kind::Number => {
                add(Shape::new(ring(self.points[0].place(0.0), 0.85), color).fill(0.45, Pattern::None).width(0.1));
                layer.word(self.points[0].place(0.5), &self.text, self.style.color(), 22.0, false, shown);
            }
            Kind::Text => layer.word(self.points[0].place(0.4), &self.text, self.style.color(), 17.0, true, shown),
            Kind::Cross => add(style.dress(Shape::new(Form::Cross { at: self.points[0].place(0.0), radius: 0.9 }, color)).width(0.12 + 0.6 * WIDTHS[usize::from(style.width) % 3].0)),
            Kind::Halo => {
                add(Shape::new(ring(self.points[0].place(0.0), 1.15), color).fill(0.16, Pattern::Moving).width(0.1));
                add(Shape::new(ring(self.points[0].place(0.0), 1.42), color).dashes(0.5, 0.3, 1.2).width(0.05));
            }
        }
        for (place, text, plate) in words {
            layer.word(place, &text, self.style.color(), 13.5, plate, shown);
        }
    }
    /// How far a place of the ground lies from its lines; inside a small thing: 0.
    pub fn distance(&self, units: &Units, at: [f32; 2]) -> f32 {
        let Some(points) = self.places(units) else { return f32::MAX };
        let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else { return f32::MAX };
        let along = |all: &[[f32; 2]]| all.windows(2).map(|two| to_line(two[0], two[1], at)).fold(f32::MAX, f32::min);
        match self.kind {
            Kind::Circle | Kind::Dome => (far(first, at) - far(first, last)).abs().min(far(first, at)),
            Kind::Reach => self.rings.iter().map(|ring| (far(first, at) - ring.0).abs()).fold(far(first, at), f32::min),
            Kind::Arc => along(&bow(first, last)),
            Kind::Box | Kind::Polygon => along(&points).min(to_line(last, first, at)),
            Kind::Slice => {
                let (radius, toward) = (far(first, last), (last[1] - first[1]).atan2(last[0] - first[0]));
                let rim = (0..=12).map(|k| toward - SLICE + 2.0 * SLICE * k as f32 / 12.0).map(|turn| [first[0] + radius * turn.cos(), first[1] + radius * turn.sin()]);
                along(&std::iter::once(first).chain(rim).chain([first]).collect::<Vec<_>>())
            }
            kind if kind.is_one_point() => (far(first, at) - 0.8).max(0.0),
            _ => along(&points),
        }
    }
    pub fn shift(&mut self, by: [f32; 2], units: &Units) {
        for point in &mut self.points {
            // what is moved lets its units go
            if let Some(at) = units.get(&point.unit) {
                *point = Point { at: *at, unit: 0 };
            }
            point.at = [point.at[0] + by[0], point.at[1] + by[1]];
        }
    }
}
/// Half of a slice's opening: 60 degrees in all.
const SLICE: f32 = TAU / 12.0;
fn to_line(a: [f32; 2], b: [f32; 2], at: [f32; 2]) -> f32 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let t = (((at[0] - a[0]) * along[0] + (at[1] - a[1]) * along[1]) / (along[0].powi(2) + along[1].powi(2)).max(1e-6)).clamp(0.0, 1.0);
    far([a[0] + along[0] * t, a[1] + along[1] * t], at)
}
trait OrAt {
    /// Counted from a unit it stays as it is; else `at` is the middle it is counted from.
    fn or_at(self, middle: [f32; 2], unit: u32) -> Self;
}
impl OrAt for Place {
    fn or_at(mut self, middle: [f32; 2], unit: u32) -> Self {
        if unit == 0 {
            (self.at[0], self.at[1]) = (self.at[0] + middle[0], self.at[1] + middle[1]);
        }
        self
    }
}

// ---------------------------------------------------------------- with others
// A mark of a room is an arrow or a zone of two points (hots-room's wire), and the rooms' servers know only those. Any other figure goes as
// several marks in a row: the first has HEAD and its kind for a colour, `from` = how many points and the look, `to` = the first point; those
// that belong to it have MORE for a colour and two points each, then the units of the points, then the text. An older program shows arrows.
const HEAD: u8 = 0x80;
const MORE: u8 = 0xff;
/// More than a server lets through in one place would be too far away (wire.rs): numbers go in parts of 16 bits.
const LONGEST: usize = 60;

fn packed(style: Style) -> Fixed {
    i32::from(style.color) | i32::from(style.fill) << 4 | i32::from(style.line) << 8 | i32::from(style.width) << 10 | i32::from(style.walls) << 12
}
fn unpacked(v: Fixed) -> Style {
    Style { color: (v & 15) as u8, fill: (v >> 4 & 15) as u8, line: (v >> 8 & 3) as u8, width: (v >> 10 & 3) as u8, walls: v >> 12 & 1 == 1 }
}
fn is_older(figure: &Figure) -> Option<bool> {
    let plain = figure.style == Style { color: figure.style.color, ..Style::default() } && figure.style.color < 4 && figure.points.len() == 2 && figure.points.iter().all(|point| point.unit == 0);
    match figure.kind {
        Kind::Arrow if plain => Some(false),
        Kind::Circle if plain => Some(true),
        _ => None,
    }
}
fn sent(figure: &Figure) -> Vec<wire::Mark> {
    let flat = |at: [f32; 2]| [fixed(at[0]), fixed(at[1])];
    if let Some(zone) = is_older(figure) {
        return vec![wire::Mark { zone, colour: figure.style.color, from: flat(figure.points[0].at), to: flat(figure.points[1].at) }];
    }
    // a long way of the brush goes with fewer points
    let step = figure.points.len().div_ceil(LONGEST).max(1);
    let points: Vec<Point> = figure.points.iter().copied().enumerate().filter(|(k, _)| k % step == 0 || k + 1 == figure.points.len()).map(|(_, point)| point).collect();
    let text: Vec<i32> = figure.text.encode_utf16().take(80).map(i32::from).collect();
    let rings = figure.rings.iter().take(8);
    let mut numbers: Vec<i32> = points.iter().skip(1).flat_map(|point| flat(point.at)).collect();
    numbers.extend(points.iter().flat_map(|point| [(point.unit & 0xffff) as i32, (point.unit >> 16) as i32]));
    numbers.push(text.len() as i32);
    numbers.extend(text);
    numbers.push(figure.rings.len().min(8) as i32);
    for (radius, name) in rings {
        let name: Vec<i32> = name.encode_utf16().take(40).map(i32::from).collect();
        numbers.extend([fixed(*radius), name.len() as i32]);
        numbers.extend(name);
    }
    let first = wire::Mark { zone: false, colour: HEAD | figure.kind as u8, from: [points.len() as i32, packed(figure.style)], to: flat(points[0].at) };
    std::iter::once(first).chain(numbers.chunks(4).map(|four| {
        let at = |k: usize| four.get(k).copied().unwrap_or(0);
        wire::Mark { zone: false, colour: MORE, from: [at(0), at(1)], to: [at(2), at(3)] }
    })).collect()
}
/// As many of the figures as a board holds.
pub fn to_board(figures: &[Figure]) -> Board {
    let mut board = Board::new();
    for figure in figures {
        let marks = sent(figure);
        if board.len() + marks.len() > BOARD {
            break;
        }
        board.extend(marks);
    }
    board
}
pub fn of_board(board: &[wire::Mark]) -> Vec<Figure> {
    let flat = |at: [Fixed; 2]| at.map(real);
    let mut figures = Vec::new();
    let mut k = 0;
    while let Some(mark) = board.get(k) {
        k += 1;
        if mark.colour < HEAD {
            let kind = if mark.zone { Kind::Circle } else { Kind::Arrow };
            figures.push(Figure::new(kind, Style { color: mark.colour % 4, ..Style::default() }, vec![Point { at: flat(mark.from), unit: 0 }, Point { at: flat(mark.to), unit: 0 }]));
            continue;
        }
        let rest = board[k..].iter().take_while(|mark| mark.colour == MORE).count();
        let numbers: Vec<i32> = board[k..k + rest].iter().flat_map(|mark| [mark.from[0], mark.from[1], mark.to[0], mark.to[1]]).collect();
        k += rest;
        if mark.colour != MORE {
            figures.extend(read(mark, &numbers));
        }
    }
    figures
}
fn read(head: &wire::Mark, numbers: &[i32]) -> Option<Figure> {
    let kind = *KINDS.get(usize::from(head.colour & 0x7f))?;
    let count = usize::try_from(head.from[0]).ok().filter(|count| (1..=LONGEST + 1).contains(count))?;
    let mut numbers = numbers.iter().copied();
    let mut points = vec![Point { at: head.to.map(real), unit: 0 }];
    for _ in 1..count {
        points.push(Point { at: [real(numbers.next()?), real(numbers.next()?)], unit: 0 });
    }
    for point in &mut points {
        point.unit = numbers.next()? as u32 & 0xffff | (numbers.next()? as u32) << 16;
    }
    let mut text = || -> Option<String> {
        let long = usize::try_from(numbers.next()?).ok().filter(|long| *long <= 80)?;
        let letters: Vec<u16> = (0..long).map(|_| numbers.next().map(|letter| letter as u16)).collect::<Option<_>>()?;
        Some(String::from_utf16_lossy(&letters))
    };
    let own = text()?;
    let many = numbers.next()?.clamp(0, 8);
    let mut rings = Vec::new();
    for _ in 0..many {
        let radius = real(numbers.next()?);
        let long = usize::try_from(numbers.next()?).ok().filter(|long| *long <= 80)?;
        let letters: Vec<u16> = (0..long).map(|_| numbers.next().map(|letter| letter as u16)).collect::<Option<_>>()?;
        rings.push((radius.clamp(0.0, 200.0), String::from_utf16_lossy(&letters)));
    }
    let figure = Figure { kind, style: unpacked(head.from[1]), points, text: own, rings };
    figure.is_whole().then_some(figure)
}

/// The nearest of these places within `reach`.
pub fn nearest(all: impl Iterator<Item = Point>, at: [f32; 2], reach: f32) -> Option<Point> {
    all.map(|point| (far(point.at, at), point)).filter(|(away, _)| *away <= reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, point)| point)
}
/// The middle of a word's place in the world, for the picture's own scale.
pub fn height(ground: &Ground, at: [f32; 2]) -> [f32; 3] {
    [at[0], at[1], ground.at(at)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_room_gives_back_what_was_drawn() {
        let point = |x: f32, y: f32, unit: u32| Point { at: [x, y], unit };
        let style = Style { color: 5, fill: 3, line: 2, width: 2, walls: true };
        let all = vec![
            Figure::new(Kind::Arrow, Style::default(), vec![point(1.0, 2.0, 0), point(5.0, 2.5, 0)]),
            Figure::new(Kind::Polygon, style, vec![point(1.0, 2.0, 0), point(5.0, 2.5, 0), point(4.0, 9.0, 0x1234_5678)]),
            Figure { text: "Стоим тут, ждём 5 с".to_owned(), ..Figure::new(Kind::Text, style, vec![point(7.0, 7.0, 0)]) },
            Figure { rings: vec![(8.25, "атака 8,3".to_owned()), (12.0, "обзор".to_owned())], ..Figure::new(Kind::Reach, Style::default(), vec![point(7.0, 7.0, 77)]) },
            Figure::new(Kind::Circle, Style { color: 2, ..Style::default() }, vec![point(1.0, 2.0, 0), point(5.0, 2.5, 0)]),
        ];
        let board = to_board(&all);
        assert_eq!(of_board(&board), all);
        // what the older programs drew
        assert!(board[0].colour == 0 && !board[0].zone && board.last().is_some_and(|mark| mark.zone && mark.colour == 2));
        // and nothing that comes from outside breaks it
        for cut in 0..board.len() {
            of_board(&board[cut..]);
            of_board(&board[..cut]);
        }
    }
    #[test]
    fn a_rectangle_stands_straight_in_the_picture() {
        let all = corners([0.0, 0.0], [4.0, 2.0], 0.0);
        assert_eq!(all, [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]]);
    }
    /// Whatever is begun, half drawn, or read from a file or a room.
    #[test]
    fn any_figure_with_any_points() {
        let units = Units::from([(7, [3.0, 4.0])]);
        for kind in KINDS {
            for many in 0..6 {
                for walls in [false, true] {
                    for rings in [Vec::new(), vec![(5.0, "Атака 5,0".to_owned()), (12.0, "Обзор 12,0".to_owned())]] {
                        let points: Vec<Point> = (0..many).map(|k| Point { at: [k as f32, (k * k) as f32], unit: if k == 1 { 7 } else { 0 } }).collect();
                        for points in [points.clone(), points.iter().map(|_| Point { at: [2.0, 2.0], unit: 0 }).collect()] {
                            let figure = Figure { rings: rings.clone(), text: "слово".to_owned(), ..Figure::new(kind, Style { walls, ..Style::default() }, points) };
                            figure.put(&mut Layer::default(), &units, 1.0);
                            figure.put(&mut Layer::default(), &Units::new(), 1.0);
                            figure.distance(&units, [1.0, 1.0]);
                            if figure.is_whole() {
                                to_board(std::slice::from_ref(&figure));
                            }
                        }
                    }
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
