//! Forests, mountains, swamps, villages: outlines whose ground, paint and growth are made of them (native/hots-map-project/src/area.rs). A press and
//! a pull is a round one, press after press are corners.
use super::land::Eye;
use super::tools::Tool;
use super::{Editor, Going};
use crate::egui::{self, Color32, Pos2, Rect};
use crate::engine_view::Engine;
use hots_map_project::{area_of, as_another, Angle, Area, AreaSort, At, Caster, Family, Fixed, Ground, Id, OwnArea, Symmetry, FAMILIES, PARTS};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// So near, in points of the screen, a handle is taken.
const NEAR: f32 = 11.0;
/// How far out of the outline the handle stands that turns it and makes it larger, in cells.
const BESIDE: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Corner(usize),
    /// All of it.
    Whole,
    /// Turned and made larger at once.
    Turn,
}
struct Pull {
    id: Id,
    was: Area,
    part: Part,
    from: At,
    begun: Pos2,
    moves: bool,
    is_other: bool,
}
enum Drawing {
    /// Pulled from its middle.
    Round { middle: At, begun: Pos2, radius: f64 },
    Corners(Vec<At>),
}
pub(super) struct Hand {
    /// A new one is drawn; else what is there is changed.
    pub is_new: bool,
    /// How the next one will be; without an outline.
    pub sample: Area,
    pub chosen: Option<Id>,
    drawing: Option<Drawing>,
    pull: Option<Pull>,
    tuned: Option<(Id, Area)>,
    seed: u32,
    /// Those the user has kept under names of their own; read once, and after every change of them.
    own: Option<Arc<Vec<(PathBuf, OwnArea)>>>,
    /// The last one that was forgotten.
    pub forgotten: Option<OwnArea>,
}
fn folder_of_own() -> PathBuf {
    crate::portable_state_root().join("area-templates")
}
impl Default for Hand {
    fn default() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.subsec_nanos() ^ since.as_secs() as u32);
        Self { is_new: true, sample: area_of(AreaSort::Forest, &FAMILIES[0]), chosen: None, drawing: None, pull: None, tuned: None, seed, own: None, forgotten: None }
    }
}
impl Hand {
    pub fn is_down(&self) -> bool {
        self.pull.is_some() || self.tuned.is_some()
    }
    fn next_seed(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 8
    }
}
pub(super) fn name_of(area: &Area) -> &'static str {
    AreaSort::of(&area.look).map_or("Область", AreaSort::label)
}
fn far(a: At, b: At) -> f64 {
    let [x, y] = a.minus(b).real();
    x.hypot(y)
}
fn reach(area: &Area) -> f64 {
    let middle = area.middle();
    area.points.iter().map(|at| far(*at, middle)).fold(1.0, f64::max)
}

/// A texture of a family out of this map's list: itself, or what is made of the same; empty: there is none.
pub(super) fn fitted(slots: &[super::painting::Slot], family: &Family, name: &str) -> String {
    if name.is_empty() || slots.iter().any(|slot| slot.name.eq_ignore_ascii_case(name)) {
        return name.to_owned();
    }
    let stuffs = family.stuffs().into_iter().find(|one| one.0.eq_ignore_ascii_case(name)).map_or(&["Земля", "Трава", "Камень"][..], |one| one.1);
    stuffs.iter().find_map(|stuff| slots.iter().find(|slot| slot.stuff == *stuff)).map_or(String::new(), |slot| slot.name.clone())
}
impl Editor {
    /// Its textures are of this map's list: where the family's own are not there, what is made of the same.
    pub(super) fn fit_the_textures(&mut self, area: &mut Area) {
        let slots = self.slots();
        if slots.is_empty() {
            return;
        }
        let family = Family::of(&area.family);
        let fit = |name: &mut String| *name = fitted(&slots, family, name);
        area.tints.iter_mut().for_each(|tint| fit(&mut tint.texture));
        if let Some(houses) = &mut area.houses {
            fit(&mut houses.road);
        }
    }
    /// What the panel shows and changes: the chosen one, or how the next will be.
    pub(super) fn area_in_hand(&self) -> Area {
        self.areas.chosen.and_then(|id| self.project.area(id)).unwrap_or(&self.areas.sample).clone()
    }
    /// The panel has changed it. `is_held`: a slider is still being drawn; all of that is one step.
    pub(super) fn tune_area(&mut self, new: Area, is_held: bool) {
        let Some(id) = self.areas.chosen else {
            self.areas.sample = Area { points: Vec::new(), ..new };
            return;
        };
        let Some(now) = self.project.area(id).cloned() else { return };
        if now != new {
            self.areas.tuned.get_or_insert((id, now));
            self.project.remake(id, Some(new));
            self.look_soon();
        }
        if !is_held {
            self.tuned_area();
        }
    }
    fn tuned_area(&mut self) {
        if let Some((id, was)) = self.areas.tuned.take() {
            let name = format!("{}: вид", name_of(&was));
            self.area_done(id, Some(was), &name);
        }
    }
    /// Another sort or another family: the outline, its place and its chance stay.
    pub(super) fn area_as(&mut self, sort: AreaSort, family: &str) {
        let mut new = as_another(&self.area_in_hand(), sort, Family::of(family));
        self.fit_the_textures(&mut new);
        self.tune_area(new, false);
    }
    pub(super) fn own_areas(&mut self) -> Arc<Vec<(PathBuf, OwnArea)>> {
        self.areas.own.get_or_insert_with(|| Arc::new(OwnArea::all_in(&folder_of_own()))).clone()
    }
    /// What is in the hand, under a name of the user's.
    pub(super) fn keep_area(&mut self, name: &str) {
        let area = self.area_in_hand();
        let name = if name.trim().is_empty() { name_of(&area) } else { name.trim() };
        self.keep_own(&OwnArea::new(name, &area), &format!("Сохранён шаблон «{name}»"));
    }
    fn keep_own(&mut self, own: &OwnArea, done: &str) {
        match own.save(&folder_of_own()) {
            Ok(_) => self.say(done),
            Err(why) => self.say(why.to_string()),
        }
        self.areas.own = None;
    }
    pub(super) fn area_as_own(&mut self, own: &OwnArea) {
        let mut new = own.over(&self.area_in_hand());
        self.fit_the_textures(&mut new);
        self.tune_area(new, false);
    }
    pub(super) fn forget_area(&mut self, path: &Path) {
        let Some((path, own)) = self.own_areas().iter().find(|one| one.0 == path).cloned() else { return };
        match std::fs::remove_file(path) {
            Ok(()) => self.areas.forgotten = Some(own),
            Err(why) => self.say(format!("Не удалось убрать шаблон: {why}")),
        }
        self.areas.own = None;
    }
    pub(super) fn remember_area(&mut self) {
        if let Some(own) = self.areas.forgotten.take() {
            self.keep_own(&own, &format!("Шаблон «{}» снова здесь", own.name));
        }
    }
    /// Another chance in the same outline.
    pub(super) fn another_look(&mut self) {
        let seed = self.areas.next_seed();
        self.tune_area(Area { seed, ..self.area_in_hand() }, false);
    }
    /// The area at a place and what it is called.
    pub(super) fn area_there(&self, at: At) -> Option<(Id, &'static str)> {
        let id = self.area_at(at)?.0;
        Some((id, name_of(self.project.area(id)?)))
    }
    pub(super) fn edit_area(&mut self, id: Id) {
        self.let_go();
        self.chosen.clear();
        self.tool = Tool::Area;
        (self.areas.is_new, self.areas.chosen) = (false, Some(id));
    }
    /// A round one of a middling size.
    pub(super) fn area_here(&mut self, sort: AreaSort, at: At) {
        if self.ground_paint().is_none() || !self.land.is_known() {
            return self.say("Земля ещё читается");
        }
        self.let_go();
        self.chosen.clear();
        self.tool = Tool::Area;
        let family = self.areas.sample.family.clone();
        self.area_as(sort, &family);
        self.add_area(self.areas.sample.round(at, 9.0));
    }
    fn area_done(&mut self, id: Id, was: Option<Area>, name: &str) {
        if self.project.remade(id, was, name) {
            self.touched();
        }
        self.look_at_the_draft();
        if self.areas.chosen.is_some_and(|id| self.project.area(id).is_none()) {
            self.areas.chosen = None;
        }
    }
    fn add_area(&mut self, mut area: Area) {
        (area.symmetry, area.seed) = (self.project.symmetry, self.areas.next_seed());
        area.origin = area.middle();
        // two that lie on each other would be one ragged one
        if area.symmetry != Symmetry::None && area.depth(self.project.middle) > 0.0 {
            area.symmetry = Symmetry::None;
        }
        self.fit_the_textures(&mut area);
        let name = name_of(&area);
        let id = self.project.new_area(area);
        self.areas.chosen = Some(id);
        self.areas.is_new = false;
        self.area_done(id, None, name);
    }
    pub(super) fn remove_area(&mut self) {
        let Some(id) = self.areas.chosen.take() else { return };
        self.drop_the_area();
        let was = self.project.area(id).cloned();
        let name = was.as_ref().map_or("", name_of).to_lowercase();
        self.project.remake(id, None);
        self.area_done(id, was, &format!("Убрать: {name}"));
    }
    /// The same beside it, with another chance.
    pub(super) fn double_area(&mut self) {
        let Some(area) = self.areas.chosen.and_then(|id| self.project.area(id)).cloned() else { return };
        let by = reach(&area) * 1.6;
        self.add_area(area.moved(At::of(by, -by * 0.4)));
    }
    /// What grew in it stands by itself, its ground is the hand's own work now.
    pub(super) fn bake_area(&mut self) {
        self.drop_the_area();
        let (Some(id), Some(ground), Some(book), true) = (self.areas.chosen, self.ground_paint(), self.book.clone(), self.land.is_known()) else { return };
        let names = super::painting::names_in(&ground, self.project.paint());
        let (land, built, levels) = (&self.land, &self.lining.built, crate::engine_training::levels_of(&self.project.ground));
        let level = |x: i32, y: i32| levels.as_ref().and_then(|levels| super::lining::level_in(levels.0, &levels.1, x, y));
        let below = |x: i32, y: i32| Some((land.corner(x, y)? * PARTS as f32).round() as i32 - built.height(x, y));
        let alone = Caster::alone(&self.project, &Ground { below: &below, sets: &|block| ground.set(block), layer: &|set, name| super::lining::layer_in(&names, set, name), level: &level }, id);
        let has_water = self.project.area(id).is_some_and(|area| area.water.is_some());
        let changes = self.project.bake_area(&book.kinds, id, &alone, "Область стала обычной");
        self.changed(changes);
        self.areas.chosen = None;
        self.look_at_the_draft();
        self.touched();
        if has_water {
            self.say("Вода есть только у областей и рек: на её месте осталась ложбина");
        }
    }
    /// What is being drawn or pulled has not been.
    pub(super) fn drop_the_area(&mut self) {
        self.tuned_area();
        self.areas.drawing = None;
        if let Some(pull) = self.areas.pull.take() {
            self.project.remake(pull.id, Some(pull.was));
            self.look_at_the_draft();
        }
    }
    fn end_the_outline(&mut self) {
        match self.areas.drawing.take() {
            Some(Drawing::Corners(mut points)) => {
                points.dedup();
                if points.len() < 3 {
                    return self.say("Для области нужны хотя бы три точки. Проще: нажмите в середине и потяните");
                }
                self.add_area(Area { points, ..self.areas.sample.clone() });
            }
            Some(Drawing::Round { middle, radius, .. }) => self.add_area(self.areas.sample.round(middle, radius.clamp(3.0, 60.0))),
            None => {}
        }
    }
    /// The area at a place, the smallest of them, and whether that is its other side.
    fn area_at(&self, at: At) -> Option<(Id, bool)> {
        if self.layers.is_away(super::layers::Layer::Areas) {
            return None;
        }
        let all = self.project.areas().flat_map(|(id, area)| {
            let other = (area.symmetry != Symmetry::None).then(|| area.symmetry.place(at, self.project.middle));
            [Some((at, false)), other.map(|at| (at, true))].into_iter().flatten().filter(|(at, _)| area.depth(*at) > 0.0).map(move |(_, is_other)| (reach(area), id, is_other))
        });
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id, is_other)| (id, is_other))
    }
    /// The handles of the chosen one, on its own side and the other.
    fn handles(&self) -> Vec<(At, Part, bool)> {
        let Some(area) = self.areas.chosen.and_then(|id| self.project.area(id)) else { return Vec::new() };
        let turn = area.middle().plus(At::of(reach(area) + BESIDE, 0.0));
        let own = area.points.iter().enumerate().map(|(k, at)| (*at, Part::Corner(k))).chain([(turn, Part::Turn), (area.middle(), Part::Whole)]);
        let other = |at: At| area.symmetry.place(at, self.project.middle);
        own.flat_map(|(at, part)| [Some((at, part, false)), (area.symmetry != Symmetry::None).then(|| (other(at), part, true))]).flatten().collect()
    }
    fn handle_at(&self, eye: &Eye, screen: Pos2) -> Option<(Part, bool)> {
        let far = |at: At| {
            let [x, y] = at.real().map(|k| k as f32);
            Some(eye.at([x, y, self.draft([x, y])?])?.distance(screen))
        };
        self.handles().into_iter().filter_map(|(at, part, is_other)| Some((far(at)?, part, is_other))).filter(|one| one.0 <= NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, part, is_other)| (part, is_other))
    }

    /// The pointer while areas are drawn.
    pub(super) fn area_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, down, twice, alt, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.primary_down(), pointer.button_double_clicked(egui::PointerButton::Primary), input.modifiers.alt, pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let is_busy = self.areas.pull.is_some() || matches!(self.areas.drawing, Some(Drawing::Round { .. }));
        self.under.ground = (if is_busy { latest } else { hover }).and_then(|at| self.meets(&eye, at));
        if self.going != Going::Edited || !self.land.is_known() || self.ground_paint().is_none() {
            return self.drop_the_area();
        }
        let at = self.under.at();
        if right && hover.is_some() {
            match &self.areas.drawing {
                Some(Drawing::Corners(points)) if points.len() > 2 => self.end_the_outline(),
                Some(_) => self.areas.drawing = None,
                None if self.areas.pull.is_some() => self.drop_the_area(),
                None => self.let_go(),
            }
            return;
        }
        if let (true, Some(screen), Some(at)) = (pressed, hover, at) {
            self.press_area(&eye, screen, at);
        }
        if twice && hover.is_some() && !self.areas.is_new && self.areas.drawing.is_none() {
            if let (Some(screen), Some(at)) = (hover, at) {
                self.new_corner(&eye, screen, at);
            }
        }
        if let Some(Drawing::Round { middle, begun, radius }) = &mut self.areas.drawing {
            if let Some(at) = at {
                *radius = far(at, *middle);
            }
            if !down {
                let (middle, is_pulled) = (*middle, latest.is_some_and(|at| at.distance(*begun) > 8.0) && *radius > 1.5);
                if is_pulled { self.end_the_outline() } else { self.areas.drawing = Some(Drawing::Corners(vec![middle])) }
            }
            ui.ctx().request_repaint();
        }
        self.pull_on(ui, at, latest, down, alt);
        if let Some(screen) = hover {
            let handle = if self.areas.drawing.is_none() { self.handle_at(&eye, screen) } else { None };
            ui.ctx().set_cursor_icon(match handle.map(|one| one.0).or(self.areas.pull.as_ref().map(|pull| pull.part)) {
                Some(Part::Turn) => egui::CursorIcon::Alias,
                Some(_) => egui::CursorIcon::Move,
                None if self.areas.is_new => egui::CursorIcon::Crosshair,
                None => egui::CursorIcon::Default,
            });
        }
    }
    fn press_area(&mut self, eye: &Eye, screen: Pos2, at: At) {
        if let Some(Drawing::Corners(points)) = &mut self.areas.drawing {
            let is_near = |other: &At| far(*other, at) < 1.2;
            if points.last().is_some_and(is_near) || points.len() > 2 && points.first().is_some_and(is_near) { self.end_the_outline() } else { points.push(at) }
            return;
        }
        let pull = |editor: &Self, id: Id, part, is_other| Some(Pull { id, was: editor.project.area(id)?.clone(), part, from: at, begun: screen, moves: false, is_other });
        if let (Some(id), Some((part, is_other))) = (self.areas.chosen, self.handle_at(eye, screen)) {
            self.areas.pull = pull(self, id, part, is_other);
        } else if self.areas.is_new {
            self.areas.chosen = None;
            self.areas.drawing = Some(Drawing::Round { middle: at, begun: screen, radius: 0.0 });
        } else {
            let found = self.area_at(at);
            self.areas.chosen = found.map(|one| one.0);
            self.areas.pull = found.and_then(|(id, is_other)| pull(self, id, Part::Whole, is_other));
        }
    }
    fn pull_on(&mut self, ui: &egui::Ui, at: Option<At>, latest: Option<Pos2>, down: bool, alt: bool) {
        let Some(mut pull) = self.areas.pull.take() else { return };
        let (symmetry, middle) = (pull.was.symmetry, self.project.middle);
        let own = |at: At| if pull.is_other { symmetry.place(at, middle) } else { at };
        pull.moves |= latest.is_some_and(|at| at.distance(pull.begun) > 4.0);
        if let (true, Some(at)) = (pull.moves, at) {
            let (to, from) = (own(at), own(pull.from));
            let new = match pull.part {
                Part::Corner(k) => {
                    let mut area = pull.was.clone();
                    area.points[k] = to;
                    area
                }
                Part::Whole => pull.was.moved(self.caught(to.minus(from), alt, &[]).0),
                Part::Turn => {
                    let about = pull.was.middle();
                    let angle = |at: At| {
                        let [x, y] = at.minus(about).real();
                        y.atan2(x).to_degrees()
                    };
                    let (step, turn) = (if alt { 1.0 } else { 15.0 }, angle(to) - angle(from));
                    pull.was.turned(Angle::of((turn / step).round() * step), (far(to, about) / far(from, about).max(0.5)).clamp(0.2, 5.0), about)
                }
            };
            if self.project.area(pull.id) != Some(&new) {
                self.project.remake(pull.id, Some(new));
                self.look_soon();
            }
        }
        if down {
            self.areas.pull = Some(pull);
        } else if pull.moves {
            let name = name_of(&pull.was);
            let name = match pull.part {
                Part::Corner(_) => format!("{name}: край"),
                Part::Whole => format!("Сдвинуть: {}", name.to_lowercase()),
                Part::Turn => format!("Повернуть: {}", name.to_lowercase()),
            };
            self.area_done(pull.id, Some(pull.was), &name);
        }
        ui.ctx().request_repaint();
    }
    /// Where the outline was pressed twice.
    fn new_corner(&mut self, eye: &Eye, screen: Pos2, at: At) {
        let Some(was) = self.areas.chosen.and_then(|id| self.project.area(id)).cloned() else { return };
        if self.handle_at(eye, screen).is_some_and(|(part, _)| part != Part::Whole) {
            return;
        }
        let id = self.areas.chosen.expect("looked at just now");
        let own = if was.depth(at) >= -2.0 { at } else { was.symmetry.place(at, self.project.middle) };
        if was.depth(own).abs() > 2.0 {
            return;
        }
        // between the two corners that are the least way around
        let many = was.points.len();
        let way = |k: usize| far(was.points[k], own) + far(own, was.points[(k + 1) % many]) - far(was.points[k], was.points[(k + 1) % many]);
        let Some(k) = (0..many).min_by(|a, b| way(*a).total_cmp(&way(*b))) else { return };
        let mut area = was.clone();
        area.points.insert(k + 1, own);
        self.areas.pull = None;
        self.project.remake(id, Some(area));
        self.area_done(id, Some(was), "Область: новая точка");
    }
    /// The keys of the areas. False: it is not one of them.
    pub(super) fn area_key(&mut self, key: egui::Key, shift: bool) -> bool {
        use egui::Key;
        let step = self.project.grid.step.real();
        let chosen = self.areas.chosen;
        match key {
            Key::Enter if self.areas.drawing.is_some() => self.end_the_outline(),
            Key::Backspace if self.areas.drawing.is_some() => {
                if let Some(Drawing::Corners(points)) = &mut self.areas.drawing {
                    points.pop();
                    if points.is_empty() {
                        self.areas.drawing = None;
                    }
                }
            }
            Key::Escape if self.areas.drawing.is_some() || self.areas.pull.is_some() => self.drop_the_area(),
            Key::Escape if chosen.is_some() => self.areas.chosen = None,
            Key::Delete | Key::Backspace => self.remove_area(),
            Key::Space if chosen.is_some() => self.another_look(),
            Key::D if chosen.is_some() => self.double_area(),
            Key::OpenBracket | Key::CloseBracket => {
                let up = key == Key::CloseBracket;
                let area = self.area_in_hand();
                let about = area.middle();
                let new = if shift { area.turned(Angle::of(if up { 15.0 } else { -15.0 }), 1.0, about) } else { area.turned(Angle::default(), if up { 1.08 } else { 1.0 / 1.08 }, about) };
                if chosen.is_some() {
                    self.tune_area(new, false);
                }
            }
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                let by = match key {
                    Key::ArrowLeft => At::of(-step, 0.0),
                    Key::ArrowRight => At::of(step, 0.0),
                    Key::ArrowUp => At::of(0.0, step),
                    _ => At::of(0.0, -step),
                };
                if chosen.is_some() {
                    self.tune_area(self.area_in_hand().moved(by), false);
                }
            }
            _ => return false,
        }
        true
    }

    // ---- on the picture

    /// `line`: from, to, how wide, how strong; `dot`: where, how large in points of the screen.
    pub(super) fn show_the_areas(&self, line: &dyn Fn([f32; 2], [f32; 2], f32, f32), dot: &dyn Fn([f32; 2], f32, Color32)) {
        let real = |at: At| at.real().map(|k| k as f32);
        let show = |area: &Area, width: f32, strength: f32| {
            let way = area.outline();
            for pair in way.windows(2) {
                line(pair[0].map(|k| k as f32), pair[1].map(|k| k as f32), width, strength);
                if area.symmetry != Symmetry::None {
                    let [a, b] = [pair[0], pair[1]].map(|[x, y]| real(area.symmetry.place(At::of(x, y), self.project.middle)));
                    line(a, b, 1.0, strength * 0.6);
                }
            }
        };
        for (id, area) in self.project.areas() {
            let is_chosen = self.areas.chosen == Some(id);
            show(area, if is_chosen { 2.5 } else { 1.0 }, if is_chosen { 1.0 } else { 0.5 });
        }
        let handles = self.handles();
        if let Some(area) = self.areas.chosen.and_then(|id| self.project.area(id)) {
            let middle = area.middle();
            line(real(middle.plus(At::of(reach(area), 0.0))), real(middle.plus(At::of(reach(area) + BESIDE, 0.0))), 1.5, 0.9);
        }
        for (at, part, is_other) in handles {
            let (radius, color) = match part {
                Part::Corner(_) => (5.5, Color32::WHITE),
                Part::Whole => (8.0, Color32::from_rgb(255, 214, 102)),
                Part::Turn => (8.0, Color32::from_rgb(120, 214, 255)),
            };
            dot(real(at), if is_other { radius * 0.6 } else { radius }, if is_other { color.gamma_multiply(0.5) } else { color });
        }
        match &self.areas.drawing {
            Some(Drawing::Round { middle, radius, .. }) if *radius > 0.5 => show(&Area { symmetry: self.project.symmetry, ..self.areas.sample.round(*middle, *radius) }, 2.5, 1.0),
            Some(Drawing::Corners(points)) => {
                let mut points = points.clone();
                points.iter().for_each(|at| dot(real(*at), 5.5, Color32::WHITE));
                points.extend(self.under.at());
                if points.len() > 2 {
                    show(&Area { points, symmetry: self.project.symmetry, ..self.areas.sample.clone() }, 2.0, 1.0);
                } else if let [a, b] = points[..] {
                    line(real(a), real(b), 2.0, 1.0);
                }
            }
            _ => {}
        }
    }
    pub(super) fn area_hint(&self) -> String {
        match &self.areas.drawing {
            Some(Drawing::Corners(points)) => format!("Точек: {}   Enter — готово   Backspace — убрать последнюю   Esc — бросить", points.len()),
            Some(Drawing::Round { radius, .. }) => format!("Радиус {} клеток", super::overlay::number((radius * 2.0).round() / 2.0)),
            None if self.areas.chosen.is_some() => "Тяните область, точки края или голубую ручку (поворот и размер)   Пробел — другой вид   D — копия   Del — убрать".to_owned(),
            None if self.areas.is_new => "Нажмите в середине и потяните, или обойдите край щелчками".to_owned(),
            None => "Щёлкните область, чтобы выбрать её".to_owned(),
        }
    }
    pub(super) fn areas_report(&self) -> serde_json::Value {
        serde_json::json!({
            "chosen": self.areas.chosen.map(|id| id.0), "is_new": self.areas.is_new, "sort": self.areas.sample.look, "family": self.areas.sample.family,
            "all": self.project.areas().map(|(id, area)| serde_json::json!({"id": id.0, "look": area.look, "family": area.family, "seed": area.seed, "points": area.points.len(), "middle": area.middle().real(), "reach": reach(area),
                "grown": self.project.all_things().filter(|(thing, _)| self.project.grows_in(*thing) == Some(id)).count()})).collect::<Vec<_>>(),
        })
    }
    /// `engine editor area sort SORT [FAMILY] | round X Y RADIUS | choose X Y | another | move DX DY | turn DEGREES SIZE | double | bake | remove`
    pub(super) fn area_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let numbers: Vec<f64> = words.iter().skip(1).filter_map(|word| word.parse().ok()).collect();
        let place = || numbers.first().zip(numbers.get(1)).map(|(x, y)| At::of(*x, *y)).ok_or("x y");
        if !self.land.is_known() || self.ground_paint().is_none() {
            return Err("the ground is not known yet".into());
        }
        if self.tool != Tool::Area {
            self.let_go();
            self.tool = Tool::Area;
        }
        match words[..] {
            ["sort", sort, ..] => {
                self.areas.chosen = None;
                self.areas.is_new = true;
                let family = words.get(2).map_or(self.areas.sample.family.clone(), |word| (*word).to_owned());
                self.area_as(AreaSort::of(sort).ok_or("which sort?")?, &family);
            }
            ["round", ..] => self.add_area(self.areas.sample.round(place()?, *numbers.get(2).ok_or("radius")?)),
            ["choose", ..] => {
                self.areas.is_new = false;
                self.areas.chosen = Some(self.area_at(place()?).ok_or("no area there")?.0);
            }
            ["another"] => self.another_look(),
            ["move", ..] => self.tune_area(self.area_in_hand().moved(place()?), false),
            ["turn", ..] => {
                let (area, [by, size]) = (self.area_in_hand(), [0, 1].map(|k| numbers.get(k).copied().unwrap_or(1.0)));
                self.tune_area(area.turned(Angle::of(by), size, area.middle()), false);
            }
            ["height", ..] => {
                let mut area = self.area_in_hand();
                area.land.height = Fixed::of(*numbers.first().ok_or("height")?);
                self.tune_area(area, false);
            }
            ["double"] => self.double_area(),
            ["bake"] => self.bake_area(),
            ["remove"] => self.remove_area(),
            ["keep", ..] => self.keep_area(rest[4..].trim()),
            ["remember"] => self.remember_area(),
            ["own" | "forget", ..] => {
                let name = rest[words[0].len()..].trim();
                let (path, own) = self.own_areas().iter().find(|one| one.1.name == name).cloned().ok_or("no such template")?;
                if words[0] == "own" { self.area_as_own(&own) } else { self.forget_area(&path) }
            }
            _ => return Err("area what?".into()),
        }
        Ok(())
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
