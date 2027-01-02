//! Drawing over the match: figures that lie on the ground and go with the heroes (figure.rs), the bar with the tools and their looks. A press
//! into the picture is a place of the ground at once: the client has the camera of just this picture and the heights of the map. With the
//! magnet a point jumps to the middle of a hero, a building or another figure's point; one that caught a hero stays with him.
//! The builder of scenarios shows its zones here and asks for places (`catch`), a room gets the figures as a board.
use super::figure::{self, corners, far, nearest, Figure, Kind, Point, Style, Units, COLORS, FILLS, LINES, WIDTHS};
use super::{ring_at, Layer, View};
use crate::egui::{self, Color32, Key, Modifiers, PointerButton, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::engine_lessons::data::{self, ABILITIES, UNITS};
use crate::engine_lessons::scenario::Drawn;
use crate::engine_view::Engine;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_play::play::ar::{Form, Pattern, Place, Shape};
use hots_play::play::surface::look::{Answer, Ask};
use hots_play::play::surface::Shared;
use hots_room::wire::Board;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Tool {
    #[default]
    None,
    Select,
    /// Its trail goes out by itself.
    Pointer,
    Draw(Kind),
    Erase,
}
/// What the builder of scenarios asks to be shown on the ground: a zone, or only a place (its radius is 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Catch {
    Zone,
    Point,
}
/// What a unit reaches, by its data: Kind::Reach shows it.
#[derive(Clone, Debug)]
struct Reach {
    /// 0 the attack, 1 the sight, 2 an ability.
    what: usize,
    radius: f32,
    name: String,
}
/// One's own switches of the bar: a new match keeps them.
#[derive(Clone, Copy, Debug)]
struct Wishes {
    style: Style,
    magnet: bool,
    reaches: [bool; 3],
}
impl Default for Wishes {
    fn default() -> Self {
        Self { style: Style::default(), magnet: true, reaches: [true, false, true] }
    }
}
/// What is being drawn, before it is a figure.
#[derive(Clone, Debug, Default)]
struct Begun {
    points: Vec<Point>,
    /// The button is down since the first point; let go at once, the second point comes with the next press.
    is_held: bool,
}
#[derive(Clone, Copy, Debug)]
struct Held {
    /// None: the whole figure.
    point: Option<usize>,
    from: [f32; 2],
    moved: bool,
}
#[derive(Default)]
pub struct Marks {
    pub open: bool,
    tool: Tool,
    wishes: Wishes,
    figures: Vec<Figure>,
    /// What another one shows, who leads the room.
    others: Vec<Figure>,
    before: Vec<Vec<Figure>>,
    after: Vec<Vec<Figure>>,
    begun: Option<Begun>,
    chosen: Option<usize>,
    held: Option<Held>,
    trail: VecDeque<([f32; 2], Instant)>,
    typing: Option<(Point, String)>,
    /// The units' kinds whose reach is known, and those asked for.
    reach: HashMap<String, Vec<Reach>>,
    reach_to_come: Option<(String, Point, Receiver<Vec<Reach>>)>,
    /// The zones of a scenario: in the picture as long as it goes on.
    goals: Vec<[f32; 3]>,
    /// The routes and the sides of areas in it: their points, and whether they have a head.
    ways: Vec<(Vec<[f32; 2]>, bool)>,
    /// The next thing drawn is no figure: the builder asked for a place.
    catch: Option<Catch>,
    caught: Option<[f32; 3]>,
    /// The place under the pointer.
    under: Option<Point>,
}

/// A trail of the pointer is seen so long.
const TRAIL: Duration = Duration::from_millis(1600);
/// So near to another thing (in points of the screen) the magnet takes a place, and a figure a press.
const NEAR: f32 = 22.0;
const UNDO: usize = 60;

fn point(at: [f32; 2]) -> Point {
    Point { at, unit: 0 }
}
/// The way of the hand with fewer points: none that is taken away lay farther than `off` from what stays.
fn fewer(points: &[[f32; 2]], off: f32) -> Vec<[f32; 2]> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return Vec::new() };
    let away = |at: &[f32; 2]| {
        let along = [last[0] - first[0], last[1] - first[1]];
        let t = (((at[0] - first[0]) * along[0] + (at[1] - first[1]) * along[1]) / (along[0].powi(2) + along[1].powi(2)).max(1e-6)).clamp(0.0, 1.0);
        far([first[0] + along[0] * t, first[1] + along[1] * t], *at)
    };
    match points.iter().enumerate().map(|(k, at)| (k, away(at))).max_by(|a, b| a.1.total_cmp(&b.1)) {
        Some((k, most)) if most > off && k > 0 && k + 1 < points.len() => {
            let mut all = fewer(&points[..=k], off);
            all.pop();
            all.extend(fewer(&points[k..], off));
            all
        }
        _ => vec![*first, *last],
    }
}

impl Marks {
    /// Another match: the figures go, the way one draws stays.
    pub fn anew(&self) -> Self {
        Self { wishes: self.wishes, ..Self::default() }
    }
    pub fn is_on(&self) -> bool {
        self.open || self.catch.is_some()
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "tool": format!("{:?}", self.tool), "marks": self.figures, "others": self.others.len(), "goals": self.goals.len(), "undo": self.before.len(),
            "under": self.under, "chosen": self.chosen, "begun": self.begun.as_ref().map(|begun| begun.points.len()),
        })
    }
    pub fn show_goal(&mut self, zone: Option<[f32; 3]>) {
        self.show_goals(zone.as_slice());
    }
    pub fn show_goals(&mut self, zones: &[[f32; 3]]) {
        self.goals = zones.to_vec();
    }
    pub fn show_ways(&mut self, ways: &[(Vec<[f32; 2]>, bool)]) {
        self.ways = ways.to_vec();
    }
    pub fn catch(&mut self, what: Option<Catch>) {
        (self.catch, self.caught, self.begun) = (what, None, None);
        self.tool = Tool::None;
    }
    pub fn catches(&self) -> Option<Catch> {
        self.catch
    }
    pub fn caught(&mut self) -> Option<[f32; 3]> {
        self.caught.take()
    }
    /// Where the goals' zones have their middle.
    pub fn middles(&self) -> Vec<[f32; 2]> {
        self.goals.iter().map(|[x, y, _]| [*x, *y]).collect()
    }
    /// One's own figures as a scenario keeps them, and back again. The file's older fields stay right for the older programs.
    pub fn drawn(&self) -> Vec<Drawn> {
        self.figures.iter().map(|figure| {
            let (from, to) = (figure.points[0].at, figure.points[figure.points.len() - 1].at);
            Drawn { zone: figure.kind == Kind::Circle, color: figure.style.color, from, to, figure: Some(figure.clone()) }
        }).collect()
    }
    pub fn draw(&mut self, all: &[Drawn]) {
        self.change();
        self.figures = all.iter().map(|one| {
            let plain = || Figure::new(if one.zone { Kind::Circle } else { Kind::Arrow }, Style { color: one.color % 4, ..Style::default() }, vec![point(one.from), point(one.to)]);
            one.figure.clone().filter(Figure::is_whole).unwrap_or_else(plain)
        }).collect();
    }
    /// Middle and radius of the zone drawn last.
    pub fn last_zone(&self) -> Option<[f32; 3]> {
        let zone = self.figures.iter().rfind(|figure| matches!(figure.kind, Kind::Circle | Kind::Dome))?;
        let (middle, side) = (zone.points.first()?.at, zone.points.get(1)?.at);
        Some([middle[0], middle[1], far(middle, side)])
    }
    pub fn board(&self) -> Board {
        figure::to_board(&self.figures)
    }
    pub fn show_board(&mut self, board: Option<&Board>) {
        self.others = board.map(|board| figure::of_board(board)).unwrap_or_default();
    }

    /// What is there now can be had back.
    fn change(&mut self) {
        self.before.push(self.figures.clone());
        if self.before.len() > UNDO {
            self.before.remove(0);
        }
        self.after.clear();
        self.chosen = None;
    }
    fn back(&mut self, again: bool) {
        let (from, to) = if again { (&mut self.after, &mut self.before) } else { (&mut self.before, &mut self.after) };
        if let Some(figures) = from.pop() {
            to.push(std::mem::replace(&mut self.figures, figures));
            (self.chosen, self.held) = (None, None);
        }
    }
    fn add(&mut self, figure: Figure) {
        if figure.is_whole() {
            self.change();
            self.figures.push(figure);
            crate::diagnostics::event(&format!("drawing committed count={}",self.figures.len()));
        }
    }
    fn next_number(&self) -> String {
        let most = self.figures.iter().filter(|figure| figure.kind == Kind::Number).filter_map(|figure| figure.text.parse::<u32>().ok()).max();
        (most.unwrap_or(0) + 1).to_string()
    }
    fn take(&mut self, tool: Tool) {
        self.tool = if self.tool == tool { Tool::None } else { tool };
        (self.begun, self.held, self.typing) = (None, None, None);
        if self.tool != Tool::Select {
            self.chosen = None;
        }
    }
    /// The figure being drawn, with its last point under the pointer.
    fn preview(&self, kind: Kind, under: Option<Point>, yaw: f32) -> Option<Figure> {
        let mut points = self.begun.as_ref()?.points.clone();
        if kind != Kind::Brush {
            points.extend(under);
        }
        if kind == Kind::Box && points.len() >= 2 {
            points = corners(points[0].at, points[1].at, yaw).map(point).to_vec();
        }
        Some(Figure::new(kind, self.wishes.style, points))
    }
    fn finish(&mut self, kind: Kind, last: Option<Point>, yaw: f32) {
        let figure = self.preview(kind, last, yaw);
        self.begun = None;
        if let Some(mut figure) = figure {
            if kind == Kind::Brush {
                let flat: Vec<[f32; 2]> = figure.points.iter().map(|point| point.at).collect();
                let mut off = 0.12;
                let mut all = fewer(&flat, off);
                while all.len() > 40 {
                    off *= 1.5;
                    all = fewer(&flat, off);
                }
                figure.points = all.into_iter().map(point).collect();
            }
            self.add(figure);
        }
    }
    fn reach_figure(&self, kind: &str, at: Point) -> Option<Figure> {
        let all = self.reach.get(kind)?;
        let rings = all.iter().filter(|reach| self.wishes.reaches[reach.what]).map(|reach| (reach.radius, reach.name.clone())).collect::<Vec<_>>();
        (!rings.is_empty()).then(|| Figure { rings, ..Figure::new(Kind::Reach, self.wishes.style, vec![at]) })
    }
}

/// How far a unit hits, sees and casts: ring radii from its middle. An attack goes from the edge of the body (CWeapon Range), an ability from the middle.
fn reaches(shared: &Shared, unit: &str) -> Option<Vec<Reach>> {
    const WEAPONS: u32 = 91;
    const LAYOUT: &str = "CardLayouts[0].LayoutButtons";
    let words = |asks: Vec<Ask>| -> Option<Vec<String>> {
        Some(data::all(shared, asks)?.into_iter().map(|answer| match answer { Answer::Text(text) => text, Answer::Number(number) => number.to_string(), _ => String::new() }).collect())
    };
    let own = |field: String| Ask::Field(UNITS, unit.to_owned(), field);
    let number = |text: &String| text.parse::<f32>().unwrap_or(0.0);
    let told = words(vec![own("Radius".into()), own("Sight".into()), Ask::Count(UNITS, unit.to_owned(), "WeaponArray".into()), Ask::Count(UNITS, unit.to_owned(), LAYOUT.into())])?;
    let (body, sight, weapons, buttons) = (number(&told[0]), number(&told[1]), number(&told[2]) as usize, number(&told[3]) as usize);
    let links = words((0..weapons).map(|k| own(format!("WeaponArray[{k}].Link"))).collect())?;
    let ranges = words(links.iter().filter(|link| !link.is_empty()).map(|link| Ask::Field(WEAPONS, link.clone(), "Range".into())).collect())?;
    let weapon = ranges.iter().map(number).fold(0.0, f32::max);
    let mut all = Vec::new();
    if weapon > 0.0 {
        all.push(Reach { what: 0, radius: body + weapon, name: format!("Атака {}", figure::told(weapon)) });
    }
    if sight > 0.0 {
        all.push(Reach { what: 1, radius: sight, name: format!("Обзор {}", figure::told(sight)) });
    }
    let card = words((0..buttons).flat_map(|k| ["Slot", "AbilCmd", "Face"].map(|part| own(format!("{LAYOUT}[{k}].{part}")))).collect())?;
    let slots = [("Ability1", "Q"), ("Ability2", "W"), ("Ability3", "E"), ("Heroic", "R"), ("Trait", "D")];
    let card: Vec<(&str, String, String)> = card.chunks_exact(3).filter_map(|one| {
        let key = slots.iter().find(|slot| slot.0 == one[0])?.1;
        let ability = one[1].split(',').next().filter(|ability| !ability.is_empty())?;
        Some((key, ability.to_owned(), one[2].clone()))
    }).collect();
    let told = words(card.iter().flat_map(|(_, ability, face)| [Ask::Field(ABILITIES, ability.clone(), "Range[0]".into()), Ask::Text(format!("Button/Name/{face}"))]).collect())?;
    for ((key, ..), told) in card.iter().zip(told.chunks_exact(2)) {
        let range = number(&told[0]);
        // 500 is the data's word for "anywhere"
        if range > 0.0 && range < 100.0 && !all.iter().any(|reach: &Reach| reach.what == 2 && reach.radius == range && reach.name.starts_with(key)) {
            all.push(Reach { what: 2, radius: range, name: format!("{key} {} {}", told[1], figure::told(range)) });
        }
    }
    Some(all)
}

/// The unit of a kind that has a reach and lies nearest: heroes, buildings, camps.
fn unit_at(engine: &Engine, at: [f32; 2], reach: f32) -> Option<(Point, String)> {
    let seen = engine.seen();
    let one = seen.units.iter().filter(|unit| unit.alive && unit.life_max > 1.0).map(|unit| (far(unit.at, at), unit)).filter(|(away, _)| *away <= reach).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
    let kind = seen.kinds.get(&one.kind)?;
    let is_hero = engine.tactics.hero_of(Some(kind)).is_some();
    Some((Point { at: one.at, unit: if is_hero { one.tag } else { 0 } }, kind.clone()))
}

/// Adds what is drawn to the picture. Whether the pointer is taken: the world does not hear of it.
pub fn in_the_picture(ui: &mut egui::Ui, response: &egui::Response, engine: &mut Engine, view: &View, units: &Units, layer: &mut Layer) -> bool {
    let time = ui.input(|input| input.time) as f32;
    let marks = &mut engine.lessons.marks;
    for [x, y, radius] in &marks.goals {
        let gold = figure::rgba(COLORS[2].0);
        let radius = if *radius > 0.0 { *radius } else { 0.7 };
        layer.shapes.push(Shape::new(ring_at(Place::ground([*x, *y]), radius), gold).fill(0.2, Pattern::Moving).width(0.12));
        layer.shapes.push(Shape::new(ring_at(Place::ground([*x, *y]), radius + 0.35), gold).dashes(0.6, 0.4, 0.8).width(0.05));
    }
    for (points, head) in &marks.ways {
        let points = points.iter().map(|at| Place::ground(*at)).collect();
        let way = Shape::new(Form::Way { points, head: if *head { 1.1 } else { 0.0 } }, figure::rgba(COLORS[2].0));
        layer.shapes.push(way.dashes(1.0, 0.55, 1.2).width(0.16));
    }
    marks.figures.iter().chain(&marks.others).for_each(|figure| figure.put(layer, units, 1.0));
    marks.trail.retain(|(_, at)| at.elapsed() < TRAIL);
    if marks.trail.len() > 1 {
        // pieces of one age each, so that it goes out from its end
        let trail: Vec<_> = marks.trail.iter().copied().collect();
        for piece in trail.chunks(6).enumerate().map(|(k, _)| &trail[k * 6..(k * 6 + 7).min(trail.len())]).filter(|piece| piece.len() > 1) {
            let shown = 1.0 - piece[0].1.elapsed().as_secs_f32() / TRAIL.as_secs_f32();
            let points = piece.iter().map(|(at, _)| Place::ground(*at)).collect();
            layer.shapes.push(Shape::new(Form::Way { points, head: 0.0 }, figure::rgba(marks.wishes.style.color())).width(0.22).glow(1.6).shown(shown.clamp(0.0, 1.0)));
        }
        ui.ctx().request_repaint();
    }
    if !engine.lessons.marks.is_on() {
        return false;
    }
    if engine.lessons.marks.open {
        bar(ui, engine, view);
    }
    reaches_come(engine);
    typing(ui, engine, view);
    let marks = &mut engine.lessons.marks;
    let is_typing = marks.typing.is_some() || ui.ctx().wants_keyboard_input();
    if !is_typing && marks.open {
        let (undo, again) = ui.input_mut(|input| (input.consume_key(Modifiers::COMMAND, Key::Z), input.consume_key(Modifiers::COMMAND, Key::Y) || input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)));
        if undo || again {
            marks.back(again);
        }
        if let Some(k) = marks.chosen.filter(|_| ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete))) {
            marks.change();
            marks.figures.remove(k);
        }
    }
    if marks.tool == Tool::None && marks.catch.is_none() {
        return false;
    }
    if !is_typing && ui.input(|input| input.key_pressed(Key::Escape)) {
        // one step back: what is being drawn, then the tool
        if marks.catch.is_some() {
            marks.catch(None);
        } else if marks.begun.take().is_none() && marks.chosen.take().is_none() {
            marks.tool = Tool::None;
        }
        return true;
    }

    // the place under the pointer
    let pointer = response.hover_pos().filter(|at| view.whole.contains(*at));
    let free = pointer.and_then(|at| view.ground_at(at));
    let near = pointer.zip(free).and_then(|(at, here)| Some(far(view.ground_at(at + Vec2::new(NEAR, 0.0))?, here))).unwrap_or(1.0).clamp(0.4, 6.0);
    let shift = ui.input(|input| input.modifiers.shift);
    let magnet = engine.lessons.marks.wishes.magnet && !matches!(engine.lessons.marks.tool, Tool::Pointer | Tool::Draw(Kind::Brush) | Tool::Erase);
    let caught = free.filter(|_| magnet).and_then(|at| {
        let marks = &engine.lessons.marks;
        let held = marks.held.and(marks.chosen);
        let points = marks.figures.iter().chain(&marks.others).enumerate().filter(|(k, figure)| Some(*k) != held && figure.kind != Kind::Brush).flat_map(|(_, figure)| figure.points.iter()).filter_map(|point| {
            if point.unit == 0 { Some(*point) } else { units.get(&point.unit).map(|at| Point { at: *at, unit: point.unit }) }
        });
        let unit = unit_at(engine, at, near).map(|(point, _)| point);
        nearest(points.chain(unit), at, near)
    });
    let marks = &mut engine.lessons.marks;
    let mut under = caught.or(free.map(point));
    if let (Some(here), Some(from), true, true) = (&mut under, marks.begun.as_ref().and_then(|begun| begun.points.last()), shift, caught.is_none()) {
        // steps of 15 degrees
        const STEP: f32 = std::f32::consts::PI / 12.0;
        let from = units.get(&from.unit).copied().unwrap_or(from.at);
        let turn = view.yaw + (((here.at[1] - from[1]).atan2(here.at[0] - from[0]) - view.yaw) / STEP).round() * STEP;
        let long = far(here.at, from);
        here.at = [from[0] + long * turn.cos(), from[1] + long * turn.sin()];
    }
    marks.under = under;
    if let Some(at) = caught {
        // the magnet has it
        let white = figure::rgba(Color32::WHITE);
        layer.shapes.push(Shape::new(ring_at(at.place(0.0), 0.55 + 0.06 * (time * 7.0).sin()), white).width(0.07));
        layer.shapes.push(Shape::new(ring_at(at.place(0.0), 0.12), white).fill(1.0, Pattern::None).width(0.04));
    }
    let (pressed, down, twice, second, enter, less) = ui.input(|input| {
        let pointer = &input.pointer;
        (pointer.button_pressed(PointerButton::Primary), pointer.button_down(PointerButton::Primary), pointer.button_double_clicked(PointerButton::Primary), pointer.button_pressed(PointerButton::Secondary),
            input.key_pressed(Key::Enter), input.key_pressed(Key::Backspace))
    });
    if pressed {
        crate::diagnostics::event(&format!("drawing click tool={:?} over_map={} ground_hit={} typing={is_typing}",marks.tool,pointer.is_some(),free.is_some()));
    }
    let pressed = pressed && pointer.is_some();
    if response.hovered() {
        ui.ctx().set_cursor_icon(if marks.tool == Tool::Select { egui::CursorIcon::Default } else { egui::CursorIcon::Crosshair });
    }
    if let Some(what) = marks.catch {
        catching(marks, what, under, pressed, down, layer);
        return response.hovered();
    }
    match marks.tool {
        Tool::None => {}
        Tool::Pointer => {
            if let Some(at) = free.filter(|_| down) {
                if marks.trail.back().is_none_or(|(last, _)| far(*last, at) > 0.12) {
                    marks.trail.push_back((at, Instant::now()));
                }
                layer.shapes.push(Shape::new(ring_at(Place::ground(at), 0.35), figure::rgba(marks.wishes.style.color())).fill(0.7, Pattern::None).glow(2.0));
            } else if !down && marks.trail.back().is_some_and(|(at, _)| at[0].is_finite()) {
                // the next trail does not begin at the end of this one
                if pressed {
                    marks.trail.clear();
                }
            }
        }
        Tool::Erase => {
            if let Some(at) = free.filter(|_| down && response.is_pointer_button_down_on()) {
                let one = marks.figures.iter().enumerate().map(|(k, figure)| (k, figure.distance(units, at))).filter(|(_, away)| *away < near * 0.7).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((k, _)) = one {
                    marks.change();
                    marks.figures.remove(k);
                }
            }
        }
        Tool::Select => select(marks, units, free, under, near, pressed, down, layer),
        Tool::Draw(kind) if kind.is_one_point() => {
            if let Some(at) = under {
                layer.shapes.push(Shape::new(ring_at(at.place(0.0), 0.6), figure::rgba(marks.wishes.style.color())).dashes(0.3, 0.2, 0.6).width(0.06).shown(0.8));
                if pressed {
                    match kind {
                        Kind::Text => marks.typing = Some((at, String::new())),
                        Kind::Number => marks.add(Figure { text: marks.next_number(), ..Figure::new(kind, marks.wishes.style, vec![at]) }),
                        Kind::Reach => ask_the_reach(engine, free.unwrap_or(at.at), near),
                        _ => marks.add(Figure::new(kind, marks.wishes.style, vec![at])),
                    }
                }
            }
        }
        Tool::Draw(kind) => {
            let yaw = view.yaw;
            if kind.by_clicks() {
                let first = marks.begun.as_ref().and_then(|begun| begun.points.first().copied());
                let closes = kind == Kind::Polygon && marks.begun.as_ref().is_some_and(|begun| begun.points.len() > 2) && first.zip(under).is_some_and(|(first, here)| far(first.at, here.at) < near * 0.8);
                // two quick clicks at two places are two corners
                let twice = twice && marks.begun.as_ref().and_then(|begun| begun.points.last()).zip(under).is_some_and(|(last, here)| far(last.at, here.at) < near * 0.8);
                if marks.begun.is_some() && (twice || second || enter || pressed && closes) {
                    marks.finish(kind, None, yaw);
                } else if let Some(at) = under.filter(|_| pressed) {
                    let points = &mut marks.begun.get_or_insert_default().points;
                    if points.last().is_none_or(|last| far(last.at, at.at) > 0.1) {
                        points.push(at);
                    }
                } else if let Some(begun) = marks.begun.as_mut().filter(|_| less) {
                    begun.points.pop();
                    if begun.points.is_empty() {
                        marks.begun = None;
                    }
                }
            } else if let Some(begun) = &mut marks.begun {
                if second {
                    marks.begun = None;
                } else if let Some(at) = under {
                    let long = far(begun.points[0].at, at.at);
                    if kind == Kind::Brush {
                        if begun.points.last().is_none_or(|last| far(last.at, at.at) > 0.25) && down {
                            begun.points.push(at);
                        }
                        if !down {
                            marks.finish(kind, None, yaw);
                        }
                    } else if begun.is_held && !down {
                        // pulled: this is the end; only pressed: the end comes with the next press
                        begun.is_held = false;
                        if long > near * 0.6 {
                            marks.finish(kind, Some(at), yaw);
                        }
                    } else if pressed {
                        marks.finish(kind, Some(at), yaw);
                    }
                }
            } else if let Some(at) = under.filter(|_| pressed) {
                marks.begun = Some(Begun { points: vec![at], is_held: true });
            }
            if let Some(figure) = marks.preview(kind, under, yaw) {
                figure.put(layer, units, 0.85);
                if matches!(kind, Kind::Circle | Kind::Dome | Kind::Arrow | Kind::Arc | Kind::Slice) {
                    if let [from, .., to] = figure.places(units).unwrap_or_default()[..] {
                        layer.word(Place::over(to, 0.6), &figure::told(far(from, to)), Color32::WHITE, 12.5, true, 1.0);
                    }
                }
                for at in figure.points.iter().filter(|_| kind.by_clicks()) {
                    layer.shapes.push(Shape::new(ring_at(at.place(0.0), 0.2), figure::rgba(Color32::WHITE)).fill(0.9, Pattern::None).width(0.04));
                }
            }
        }
    }
    ui.ctx().request_repaint();
    response.hovered()
}

fn catching(marks: &mut Marks, what: Catch, under: Option<Point>, pressed: bool, down: bool, layer: &mut Layer) {
    let Some(here) = under else { return };
    let gold = figure::rgba(COLORS[2].0);
    if pressed {
        marks.begun = Some(Begun { points: vec![here], is_held: true });
    }
    let from = marks.begun.as_ref().map(|begun| begun.points[0].at);
    let radius = match (what, from) {
        (Catch::Zone, Some(from)) => far(from, here.at),
        _ => 0.7,
    };
    let middle = if what == Catch::Zone { from.unwrap_or(here.at) } else { here.at };
    layer.shapes.push(Shape::new(ring_at(Place::ground(middle), radius.max(0.3)), gold).fill(0.25, Pattern::Moving));
    if let Some(from) = from.filter(|_| !down) {
        marks.caught = Some(match what {
            // a press without a pull is a zone too: as wide as a hero needs
            Catch::Zone => [from[0], from[1], if radius < 0.8 { 3.0 } else { radius }],
            Catch::Point => [here.at[0], here.at[1], 0.0],
        });
        (marks.catch, marks.begun) = (None, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn select(marks: &mut Marks, units: &Units, free: Option<[f32; 2]>, under: Option<Point>, near: f32, pressed: bool, down: bool, layer: &mut Layer) {
    let white = figure::rgba(Color32::WHITE);
    if let Some(at) = free.filter(|_| pressed) {
        let handle = marks.chosen.and_then(|k| marks.figures.get(k)).filter(|figure| figure.kind != Kind::Brush).and_then(|figure| {
            let all = figure.places(units)?;
            let one = all.iter().enumerate().map(|(k, place)| (k, far(*place, at))).min_by(|a, b| a.1.total_cmp(&b.1))?;
            (one.1 < near * 0.6).then_some(one.0)
        });
        if handle.is_none() {
            marks.chosen = marks.figures.iter().enumerate().map(|(k, figure)| (k, figure.distance(units, at))).filter(|(_, away)| *away < near).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k);
        }
        marks.held = marks.chosen.map(|_| Held { point: handle, from: at, moved: false });
        if let Some(k) = marks.chosen {
            marks.wishes.style = marks.figures[k].style;
        }
    }
    if let (Some(mut held), Some(k)) = (marks.held, marks.chosen) {
        if !down {
            marks.held = None;
        } else if let (Some(at), Some(here)) = (free, under) {
            if !held.moved && far(held.from, at) > 0.15 {
                marks.change();
                (marks.chosen, held.moved) = (Some(k), true);
            }
            if held.moved {
                let figure = &mut marks.figures[k];
                match held.point {
                    // the middle of a circle takes its border with it
                    Some(0) if matches!(figure.kind, Kind::Circle | Kind::Dome | Kind::Slice) => {
                        let from = figure.places(units).map_or(figure.points[0].at, |all| all[0]);
                        figure.shift([here.at[0] - from[0], here.at[1] - from[1]], units);
                        figure.points[0] = here;
                    }
                    Some(point) => figure.points[point] = here,
                    None => {
                        figure.shift([at[0] - held.from[0], at[1] - held.from[1]], units);
                        held.from = at;
                    }
                }
            }
            marks.held = Some(held);
        }
    }
    if let Some(places) = marks.chosen.and_then(|k| marks.figures.get(k)).filter(|figure| figure.kind != Kind::Brush).and_then(|figure| figure.places(units)) {
        for at in places {
            layer.shapes.push(Shape::new(ring_at(Place::ground(at), 0.28), white).fill(0.85, Pattern::None).width(0.06));
        }
    } else if let Some(figure) = marks.chosen.and_then(|k| marks.figures.get(k)) {
        Figure { style: Style { color: 3, width: 0, line: 2, ..figure.style }, ..figure.clone() }.put(layer, units, 0.8);
    }
}

fn ask_the_reach(engine: &mut Engine, at: [f32; 2], near: f32) {
    let Some((place, kind)) = unit_at(engine, at, near.max(1.8)) else {
        engine.refused = None;
        engine.arena.said = Some(("Щёлкните по постройке или герою: радиусы берутся из его данных".to_owned(), Instant::now()));
        return;
    };
    if let Some(figure) = engine.lessons.marks.reach_figure(&kind, place) {
        engine.lessons.marks.add(figure);
    } else if engine.lessons.marks.reach.contains_key(&kind) {
        engine.arena.said = Some(("У этой цели нет таких радиусов".to_owned(), Instant::now()));
    } else {
        let unit = kind.clone();
        let from = crate::engine_ui::in_the_background(engine, move |shared| reaches(shared, &unit));
        engine.lessons.marks.reach_to_come = Some((kind, place, from));
    }
}
fn reaches_come(engine: &mut Engine) {
    let marks = &mut engine.lessons.marks;
    let Some((kind, at, from)) = &marks.reach_to_come else { return };
    match from.try_recv() {
        Ok(all) => {
            let (kind, at) = (kind.clone(), *at);
            marks.reach_to_come = None;
            marks.reach.insert(kind.clone(), all);
            match marks.reach_figure(&kind, at) {
                Some(figure) => marks.add(figure),
                None => engine.arena.said = Some(("У этой цели нет таких радиусов".to_owned(), Instant::now())),
            }
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => marks.reach_to_come = None,
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
    }
}
/// The words are written where they will stand.
fn typing(ui: &egui::Ui, engine: &mut Engine, view: &View) {
    let marks = &mut engine.lessons.marks;
    let Some((at, mut text)) = marks.typing.take() else { return };
    let place = view.at(at.at).unwrap_or(view.whole.center());
    let p = kit::pal(ui);
    let mut done = None;
    egui::Area::new(egui::Id::new("ar text")).order(egui::Order::Foreground).fixed_pos(place).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).show(ui, |ui| {
            ui.horizontal(|ui| {
                let line = ui.add(egui::TextEdit::singleline(&mut text).hint_text("Текст на карте").desired_width(220.0).char_limit(80));
                if line.lost_focus() {
                    done = Some(ui.input(|input| input.key_pressed(Key::Enter)) && !text.trim().is_empty());
                } else {
                    line.request_focus();
                }
                if kit::icon_button(ui, icons::CHECK, false, !text.trim().is_empty(), "Готово", Some("Enter")).clicked() {
                    done = Some(true);
                }
            });
        });
    });
    match done {
        Some(true) => marks.add(Figure { text: text.trim().to_owned(), ..Figure::new(Kind::Text, marks.wishes.style, vec![at]) }),
        Some(false) => {}
        None => marks.typing = Some((at, text)),
    }
}

// ---------------------------------------------------------------- the bar
const TOOLS: [&[(Tool, &str, &str, &str)]; 5] = [
    &[(Tool::Select, icons::CURSOR, "Выбрать", "Щёлкните по фигуре: её можно двигать, тянуть за точки и перекрашивать. Delete удаляет"), (Tool::Pointer, icons::MAGIC_WAND, "Указка", "Держите кнопку и ведите: след гаснет сам")],
    &[
        (Tool::Draw(Kind::Arrow), icons::ARROW_UP_RIGHT, "Стрелка", "Потяните от начала к концу. Shift держит шаг 15°"),
        (Tool::Draw(Kind::Arc), icons::ARROW_BEND_UP_RIGHT, "Дуга", "Изогнутая стрелка: обход, прыжок"),
        (Tool::Draw(Kind::Way), icons::PATH, "Маршрут", "Щёлкайте по точкам пути. Двойной щелчок или Enter заканчивает, Backspace убирает точку"),
        (Tool::Draw(Kind::Brush), icons::SCRIBBLE, "Кисть", "Линия от руки"),
    ],
    &[
        (Tool::Draw(Kind::Circle), icons::CIRCLE_DASHED, "Круг", "Потяните от середины к краю"),
        (Tool::Draw(Kind::Box), icons::SQUARE, "Прямоугольник", "Потяните от угла к углу"),
        (Tool::Draw(Kind::Polygon), icons::POLYGON, "Полигон", "Щёлкайте по углам. Щелчок по первой точке, двойной щелчок или Enter замыкает"),
        (Tool::Draw(Kind::Slice), icons::CHART_PIE_SLICE, "Сектор", "Угол обзора или удар конусом: потяните, куда он смотрит"),
        (Tool::Draw(Kind::Dome), icons::UMBRELLA, "Купол", "Объёмный купол над зоной"),
        (Tool::Draw(Kind::Halo), icons::TARGET, "Выделить", "Кольцо под ногами: идёт за героем"),
    ],
    &[
        (Tool::Draw(Kind::Ruler), icons::RULER, "Линейка", "Расстояние в клетках игры. Магнит цепляет середину героя, постройки или точки"),
        (Tool::Draw(Kind::Tracer), icons::LINE_SEGMENT, "Трассер", "Линия между двумя героями: ходит вместе с ними и показывает расстояние"),
        (Tool::Draw(Kind::Reach), icons::CASTLE_TURRET, "Радиусы", "Щёлкните по постройке или герою: дальность атаки, обзор, умения"),
    ],
    &[
        (Tool::Draw(Kind::Number), icons::NUMBER_CIRCLE_ONE, "Номер", "Порядок действий: 1, 2, 3…"),
        (Tool::Draw(Kind::Text), icons::TEXT_T, "Текст", "Подпись на карте"),
        (Tool::Draw(Kind::Cross), icons::X_CIRCLE, "Крест", "Сюда нельзя"),
        (Tool::Erase, icons::ERASER, "Стереть", "Ведите по фигурам"),
    ],
];

fn hint(tool: Tool) -> Option<(&'static str, &'static str)> {
    TOOLS.iter().flat_map(|group| group.iter()).find(|one| one.0 == tool).map(|one| (one.2, one.3))
}
fn bar(ui: &egui::Ui, engine: &mut Engine, view: &View) {
    let p = kit::pal(ui);
    let from = view.shown.min + Vec2::new(10.0, view.below + 10.0);
    let low = view.shown.bottom() - from.y < 560.0;
    egui::Area::new(egui::Id::new("ar tools")).order(egui::Order::Foreground).fixed_pos(from).show(ui.ctx(), |ui| {
        kit::acrylic_frame(&p).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(2.0);
            let side = if low { 28.0 } else { 32.0 };
            ui.set_width(2.0 * side + 2.0);
            let marks = &mut engine.lessons.marks;
            let line = |ui: &mut egui::Ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if low { 3.0 } else { 7.0 }), Sense::hover());
                ui.painter().hline(rect.x_range().shrink(4.0), rect.center().y, Stroke::new(1.0_f32, p.stroke));
            };
            for group in TOOLS {
                for pair in group.chunks(2) {
                    ui.horizontal(|ui| {
                        for (tool, icon, name, about) in pair {
                            if kit::icon_button_sized(ui, icon, side, marks.tool == *tool, true, name, None, Some(about)).clicked() {
                                marks.take(*tool);
                            }
                        }
                    });
                }
                line(ui);
            }
            ui.horizontal(|ui| {
                if kit::icon_button_sized(ui, icons::ARROW_COUNTER_CLOCKWISE, side, false, !marks.before.is_empty(), "Отменить", Some("Ctrl+Z"), None).clicked() {
                    marks.back(false);
                }
                if kit::icon_button_sized(ui, icons::ARROW_CLOCKWISE, side, false, !marks.after.is_empty(), "Вернуть", Some("Ctrl+Y"), None).clicked() {
                    marks.back(true);
                }
            });
            ui.horizontal(|ui| {
                if kit::icon_button_sized(ui, icons::MAGNET, side, marks.wishes.magnet, true, "Магнит", None, Some("Точки прилипают к середине героев, построек и к точкам других фигур. Точка на герое идёт за ним")).clicked() {
                    marks.wishes.magnet ^= true;
                }
                if kit::icon_button_sized(ui, icons::TRASH, side, false, !marks.figures.is_empty(), "Убрать всё", None, None).clicked() {
                    marks.change();
                    marks.figures.clear();
                }
            });
            ui.horizontal(|ui| {
            if ui.selectable_label(engine.ar.flat, "2D").on_hover_text("Режим совместимости. Включите, если рисунки на карте не видны").clicked() {
                engine.ar.flat ^= true;
            }
            if kit::icon_button_sized(ui, icons::X, side, false, true, "Закрыть", None, Some("Рисунок остаётся на карте")).clicked() {
                marks.take(marks.tool);
                marks.tool = Tool::None;
                marks.open = false;
            }
            });
        });
    });
    looks(ui, engine, from + Vec2::new(2.0 * if low { 28.0 } else { 32.0 } + 28.0, 0.0), &p);
}
/// How the next figure looks, or the chosen one: beside the bar as long as a tool is in the hand.
fn looks(ui: &egui::Ui, engine: &mut Engine, at: Pos2, p: &crate::theme::Palette) {
    let marks = &mut engine.lessons.marks;
    let kind = match marks.tool {
        Tool::Draw(kind) => Some(kind),
        Tool::Select => marks.chosen.and_then(|k| marks.figures.get(k)).map(|figure| figure.kind),
        Tool::Pointer => None,
        _ => return,
    };
    let mut style = marks.wishes.style;
    egui::Area::new(egui::Id::new("ar looks")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
        kit::acrylic_frame(p).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
            ui.set_width(218.0);
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
            let (name, about) = hint(marks.tool).unwrap_or_default();
            ui.label(kit::semibold(name, 14.0).color(p.text));
            ui.label(RichText::new(about).size(12.0).color(p.text_secondary));
            if marks.tool == Tool::Select && marks.chosen.is_none() {
                return;
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for (k, (color, name)) in COLORS.into_iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    ui.painter().circle_filled(rect.center(), 8.5, color);
                    if usize::from(style.color) == k {
                        ui.painter().circle_stroke(rect.center(), 11.5, Stroke::new(2.0_f32, p.text));
                    }
                    if kit::tip(response, name, None, None).clicked() {
                        style.color = k as u8;
                    }
                }
            });
            if marks.tool == Tool::Pointer {
                return;
            }
            if kind.is_some_and(Kind::has_inside) {
                ui.horizontal(|ui| {
                    for (k, name) in FILLS.into_iter().enumerate() {
                        swatch(ui, usize::from(style.fill) == k, name, p, |painter, rect| pattern(painter, rect, k, style.color(), p)).then(|| style.fill = k as u8);
                    }
                });
            }
            if !matches!(kind, Some(Kind::Text | Kind::Number | Kind::Halo)) {
                ui.horizontal(|ui| {
                    for (k, name) in LINES.into_iter().enumerate() {
                        let is_there = !matches!(kind, Some(Kind::Ruler));
                        if is_there {
                            swatch(ui, usize::from(style.line) == k, name, p, |painter, rect| dashes(painter, rect, k, 2.0, p.text)).then(|| style.line = k as u8);
                        }
                    }
                    ui.add_space(6.0);
                    for (k, (_, name)) in WIDTHS.into_iter().enumerate() {
                        swatch(ui, usize::from(style.width) == k, name, p, |painter, rect| dashes(painter, rect, 0, [1.5, 3.0, 5.5][k], p.text)).then(|| style.width = k as u8);
                    }
                });
            }
            if kind.is_some_and(Kind::can_stand) {
                kit::switch_row(ui, icons::WALL, "Стены света", &mut style.walls);
            }
            if marks.tool == Tool::Draw(Kind::Reach) {
                for (k, (icon, name)) in [(icons::SWORD, "Атака"), (icons::EYE, "Обзор"), (icons::SPARKLE, "Умения")].into_iter().enumerate() {
                    kit::switch_row(ui, icon, name, &mut marks.wishes.reaches[k]);
                }
            }
        });
    });
    if style != marks.wishes.style {
        marks.wishes.style = style;
        if let Some(k) = marks.chosen.filter(|_| marks.tool == Tool::Select) {
            marks.change();
            marks.chosen = Some(k);
            marks.figures[k].style = style;
        }
    }
}
fn swatch(ui: &mut egui::Ui, is_chosen: bool, name: &str, p: &crate::theme::Palette, paint: impl FnOnce(&egui::Painter, Rect)) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(27.0, 26.0), Sense::click());
    let fill = if response.hovered() { p.control_hover } else { p.control };
    ui.painter().rect(rect, 5.0, fill, Stroke::new(if is_chosen { 2.0_f32 } else { 1.0 }, if is_chosen { p.accent } else { p.stroke }), StrokeKind::Inside);
    paint(&ui.painter().with_clip_rect(rect.shrink(4.0)), rect.shrink(4.0));
    kit::tip(response, name, None, None).clicked()
}
fn dashes(painter: &egui::Painter, rect: Rect, line: usize, width: f32, color: Color32) {
    let y = rect.center().y;
    if line == 0 {
        painter.hline(rect.x_range(), y, Stroke::new(width, color));
        return;
    }
    for k in 0..3 {
        let x = rect.left() + k as f32 * 7.0;
        painter.hline(x..=x + 4.0, y, Stroke::new(width, color));
    }
    if line == 2 {
        // they run
        let tip = rect.right_center();
        painter.line_segment([tip + Vec2::new(-4.0, -4.0), tip], Stroke::new(1.5_f32, color));
        painter.line_segment([tip + Vec2::new(-4.0, 4.0), tip], Stroke::new(1.5_f32, color));
    }
}
fn pattern(painter: &egui::Painter, rect: Rect, k: usize, color: Color32, p: &crate::theme::Palette) {
    let thin = Stroke::new(1.5_f32, color);
    let slanted = |by: f32| {
        for k in -4..8 {
            let x = rect.left() + k as f32 * 5.0;
            painter.line_segment([Pos2::new(x, rect.bottom()), Pos2::new(x + rect.height() * by, rect.top())], thin);
        }
    };
    match k {
        0 => {
            painter.line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(1.5_f32, p.text_tertiary));
        }
        1 => {
            painter.rect_filled(rect, 3.0, color.gamma_multiply(0.75));
        }
        2 => slanted(1.0),
        3 => {
            slanted(1.0);
            slanted(-1.0);
        }
        4 => (0..5).for_each(|k| {
            painter.vline(rect.left() + 2.0 + k as f32 * 5.0, rect.y_range(), thin);
            painter.hline(rect.x_range(), rect.top() + 2.0 + k as f32 * 5.0, thin);
        }),
        5 => (0..16).for_each(|k| {
            painter.circle_filled(rect.min + Vec2::new(3.0 + (k % 4) as f32 * 5.0, 3.0 + (k / 4) as f32 * 5.0), 1.4, color);
        }),
        _ => {
            slanted(0.6);
            painter.text(rect.right_bottom(), egui::Align2::RIGHT_BOTTOM, icons::PLAY, egui::FontId::proportional(9.0), p.text);
        }
    }
}

/// marks [open|close | tool <kind>|select|pointer|erase|none | color|fill|line|width|walls <n> | <kind> <x> <y> [<x> <y> ...] [text] | on <player> <kind> |
/// between <player> <player> <kind> | reach <player>|<x> <y> | undo|redo|clear | look]
pub fn automation(engine: &mut Engine, words: &[&str]) -> Result<(), String> {
    let kind = |word: &str| figure::KINDS.into_iter().find(|kind| format!("{kind:?}").eq_ignore_ascii_case(word) || word == "zone" && *kind == Kind::Circle).ok_or(format!("no figure {word}"));
    let hero = |engine: &Engine, player: &str| {
        let tag = player.parse().ok().and_then(|player| crate::engine_ui::hero_of_player(engine, player)).ok_or("no such hero")?;
        let at = engine.seen().units.iter().find(|unit| unit.tag == tag).map(|unit| unit.at).ok_or("he is not there")?;
        Ok::<_, String>(Point { at, unit: tag })
    };
    match words {
        [] => engine.lessons.marks.open ^= true,
        ["open"] => engine.lessons.marks.open = true,
        ["close"] => engine.lessons.marks.open = false,
        ["tool", tool] => {
            let tool = match *tool {
                "erase" => Tool::Erase,
                "select" => Tool::Select,
                "pointer" => Tool::Pointer,
                "none" => Tool::None,
                tool => Tool::Draw(kind(tool)?),
            };
            let marks = &mut engine.lessons.marks;
            marks.tool = Tool::None;
            if tool != Tool::None {
                marks.take(tool);
            }
        }
        [what @ ("color" | "fill" | "line" | "width" | "walls"), number] => {
            let number: u8 = number.parse().map_err(|_| "a number")?;
            let style = &mut engine.lessons.marks.wishes.style;
            match *what {
                "color" => style.color = number,
                "fill" => style.fill = number,
                "line" => style.line = number,
                "width" => style.width = number,
                _ => style.walls = number != 0,
            }
        }
        ["undo"] => engine.lessons.marks.back(false),
        ["redo"] => engine.lessons.marks.back(true),
        ["clear"] => {
            engine.lessons.marks.change();
            engine.lessons.marks.figures.clear();
        }
        ["look"] => engine.look_at = engine.lessons.marks.figures.first().map(|figure| figure.points[0].at),
        ["on", player, what] => {
            let at = hero(engine, player)?;
            let marks = &mut engine.lessons.marks;
            marks.add(Figure::new(kind(what)?, marks.wishes.style, vec![at]));
        }
        ["between", one, other, what] => {
            let points = vec![hero(engine, one)?, hero(engine, other)?];
            let marks = &mut engine.lessons.marks;
            marks.add(Figure::new(kind(what)?, marks.wishes.style, points));
        }
        ["reach", player] => {
            let at = hero(engine, player)?;
            ask_the_reach(engine, at.at, 1.0);
        }
        ["reach", x, y] => ask_the_reach(engine, [x.parse().map_err(|_| "x")?, y.parse().map_err(|_| "y")?], 6.0),
        [what, rest @ ..] => {
            let what = kind(what)?;
            let numbers: Vec<f32> = rest.iter().map_while(|word| word.parse().ok()).collect();
            let text = rest[numbers.len()..].join(" ");
            let mut points: Vec<Point> = numbers.chunks_exact(2).map(|at| point([at[0], at[1]])).collect();
            if what == Kind::Box && points.len() == 2 {
                points = corners(points[0].at, points[1].at, 0.0).map(point).to_vec();
            }
            let marks = &mut engine.lessons.marks;
            let text = if what == Kind::Number && text.is_empty() { marks.next_number() } else { text };
            let figure = Figure { text, ..Figure::new(what, marks.wishes.style, points) };
            if !figure.is_whole() {
                return Err("too few points".to_owned());
            }
            marks.add(figure);
        }
    }
    Ok(())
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
