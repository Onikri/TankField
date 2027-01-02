//! Roads and rivers: lines drawn point by point, that can be moved as long as the map lives. They lie over the ground and the hand's own work
//! (native/hots-map-project/src/lines.rs); the draft shows both together, the engine gets it when the map is built.
use super::land::Eye;
use super::tools::Tool;
use super::{painting, Editor, Going};
use crate::egui::{self, Color32, Mesh, Painter, Pos2, Rect};
use crate::engine_view::Engine;
use egui_phosphor::regular as icons;
use hots_formats::mpq_write::Member;
use hots_formats::repaint;
use hots_map_project::{cliffs, Area, At, Cast, Caster, Course, Fixed, Ground, Houses, Id, Line, Own, Paint, Pass, Pool, Project, Relief, Symmetry, What, BLOCK, PARTS};
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// So near, in points of the screen, a line's own point is taken.
const NEAR: f32 = 10.0;
/// The water most of the game's gardens have.
const WATER: &str = "KingsCrestGardens";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Road,
    River,
    Edit,
}
impl Kind {
    pub const ALL: [(Self, &'static str, &'static str, &'static str, &'static str); 3] = [
        (Self::Road, "road", "Дорога", icons::ROAD_HORIZON, "Щёлкайте точку за точкой, Enter или двойной щелчок кончает дорогу"),
        (Self::River, "river", "Река", icons::WAVES, "Щёлкайте точку за точкой, Enter или двойной щелчок кончает реку"),
        (Self::Edit, "edit", "Править", icons::CURSOR, "Тяните точки или всю линию. Двойной щелчок по линии ставит новую точку"),
    ];
    fn course(self) -> Option<Course> {
        match self {
            Self::Road => Some(Course::Road),
            Self::River => Some(Course::River),
            Self::Edit => None,
        }
    }
}
fn name_of(course: Course) -> &'static str {
    if course == Course::Road { "Дорога" } else { "Река" }
}
/// What the engine's map is made from: when it is the same, so is the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Source {
    relief: Relief,
    paint: Paint,
    lines: BTreeMap<Id, Line>,
    /// Without what grows there: that goes to the engine at once.
    areas: BTreeMap<Id, Area>,
    /// Where the sides of a map of one's own begin; none: where its ground has them.
    own: Option<Own>,
    /// The words of its own behind the client's script.
    script: String,
    pattern: Option<Fixed>,
}
/// Only what makes the ground.
fn bare(area: &Area) -> Area {
    let houses = area.houses.clone().map(|houses| Houses { props: Vec::new(), lamps: Vec::new(), fence: None, many: 0, ..houses });
    Area { look: String::new(), family: String::new(), growth: Vec::new(), herds: Vec::new(), houses, ..area.clone() }
}
impl Source {
    pub fn of(project: &Project) -> Self {
        Self { relief: project.relief().clone(), paint: project.paint().clone(), lines: project.lines().map(|(id, line)| (id, line.clone())).collect(), areas: project.areas().map(|(id, area)| (id, bare(area))).collect(), own: project.own.clone().filter(|own| Own::of_slug(&project.ground).as_ref() != Some(own)), script: project.script.clone(), pattern: project.pattern }
    }
    pub fn is_plain(&self) -> bool {
        self.relief.is_empty() && self.paint.is_empty() && self.lines.is_empty() && self.areas.is_empty() && self.own.is_none() && self.script.trim().is_empty() && self.pattern.is_none()
    }
}
/// What was built, told by the thread that writes the map.
pub(super) type Told = Arc<Mutex<Option<(Cast, u64)>>>;

struct Pull {
    id: Id,
    was: Line,
    /// None: all of it.
    point: Option<usize>,
    from: At,
    begun: Pos2,
    moves: bool,
    /// The line was taken on the map's other side.
    is_other: bool,
}
pub(super) struct Hand {
    pub kind: Kind,
    /// How the next road and the next river will be.
    pub samples: [Line; 2],
    /// The user has set them: no texture means none.
    is_set: [bool; 2],
    pub chosen: Option<Id>,
    drawing: Option<Line>,
    pull: Option<Pull>,
    /// The chosen line as it was before a slider of the panel was taken.
    tuned: Option<(Id, Line)>,
}
impl Default for Hand {
    fn default() -> Self {
        let samples = [Line::new(Course::Road), Line { water: WATER.to_owned(), ..Line::new(Course::River) }];
        Self { kind: Kind::Road, samples, is_set: [false; 2], chosen: None, drawing: None, pull: None, tuned: None }
    }
}
impl Hand {
    pub fn is_down(&self) -> bool {
        self.pull.is_some() || self.tuned.is_some()
    }
}
#[derive(Default)]
pub(super) struct Lining {
    pub hand: Hand,
    caster: Caster,
    /// The hand's work with the lines over it: what the map will be.
    pub cast: Cast,
    pub built: Cast,
    pub built_of: Source,
    /// The minimap in the map's file (`fresh::sum_of`).
    pub built_picture: u64,
    /// The cast is not of the project as it is now.
    pub waits: bool,
    cast_at: Option<Instant>,
    took: Duration,
}

/// Where something of the hand's own stands, or a camp is.
pub(super) struct Places {
    land: [i32; 4],
    taken: HashSet<[i32; 2]>,
    camps: Vec<(At, f64)>,
}
impl Places {
    pub fn of(editor: &Editor) -> Self {
        let camps = editor.project.things().filter_map(|(_, thing)| if let What::Camp(camp) = &thing.what { Some((thing.at, camp.radius.real() + 1.0)) } else { None });
        let own = editor.project.own.iter().flat_map(|own| own.cores.into_iter().map(|at| (at, 7.0)).chain(own.starts.into_iter().map(|at| (at, 4.0))));
        let taken = editor.project.things().filter(|(_, thing)| !thing.is_decor()).flat_map(|(_, thing)| editor.cells(thing)).collect();
        Self { land: editor.land.sides(), taken, camps: camps.chain(own).collect() }
    }
    pub fn is_open(&self, at: At, radius: f64) -> bool {
        let place = at.real();
        let reach = radius.min(1.5);
        let cells = |k: usize| (place[k] - reach).floor() as i32..=(place[k] + reach).floor() as i32;
        let far = |other: At| {
            let [x, y] = other.minus(at).real();
            x.hypot(y)
        };
        let on = |k: usize| (f64::from(self.land[k])..=f64::from(self.land[k + 2])).contains(&place[k]);
        on(0) && on(1) && !self.camps.iter().any(|(camp, wide)| far(*camp) < wide + reach) && !cells(1).any(|y| cells(0).any(|x| self.taken.contains(&[x, y])))
    }
}

/// The layer a texture is in a set of the map's list.
pub(super) fn layer_in(names: &[String], set: usize, name: &str) -> Option<u8> {
    names.iter().skip(set * 8).take(8).position(|one| one.eq_ignore_ascii_case(name)).map(|layer| layer as u8)
}
/// Which of the heights of the cliffs a corner of the map stands on.
pub(super) fn level_in([wide, high]: [i32; 2], levels: &[u8], x: i32, y: i32) -> Option<u8> {
    ((0..wide).contains(&x) && (0..high).contains(&y)).then(|| levels[(y * wide + x) as usize])
}
fn cast_of(project: &Project, members: &[Member]) -> Result<Cast, String> {
    let ground = repaint::Paint::read(members)?;
    let ([wide, high], heights) = hots_formats::reshape::heights(members)?;
    let (size, levels) = hots_formats::cliffs::levels(members)?;
    let names = painting::names_in(&ground, project.paint());
    let below = |x: i32, y: i32| ((0..wide).contains(&x) && (0..high).contains(&y)).then(|| heights[(y * wide + x) as usize]);
    Ok(Caster::default().cast(project, &Ground { below: &below, sets: &|block| ground.set(block), layer: &|set, name| layer_in(&names, set, name), level: &|x, y| level_in(size, &levels, x, y) }))
}
/// The heights of the ground, where one can walk and what hides one from another, in a map's members.
pub(super) fn lay(project: &Project, cast: &Cast, members: &mut Vec<Member>) -> Result<(), String> {
    let shut = |x: i32, y: i32| match cast.relief.pass(x, y) {
        Pass::Own => None,
        Pass::Shut => Some(true),
        Pass::Open => Some(false),
    };
    hots_formats::reshape::reshape(members, |x, y| cast.relief.height(x, y), shut)?;
    if project.own.is_some() {
        // the water and what is no higher than the way beside it hide nobody
        hots_formats::reshape::blind(members, |x, y| [[0, 0], [1, 0], [0, 1], [1, 1]].iter().all(|[i, j]| cast.relief.height(x + i, y + j) >= -PARTS / 4) && !cast.cliffs.is_pit(x, y))?;
    }
    let tiles = hots_formats::cliffs::tiles_of(members);
    let (sets, is_bottomless) = (cliffs::sets_of(&tiles), cliffs::is_bottomless(&tiles));
    let walls: Vec<_> = cast.cliffs.cells().map(|(at, cell)| hots_formats::cliffs::Wall {
        at, nine: cell.nine(), quarters: cell.quarters(), set: (!cell.is_even()).then(|| (sets[usize::from(cell.is_made)].to_owned(), cell.variant)), is_open: is_bottomless && cell.is_pit(),
    }).collect();
    let slopes: Vec<_> = cast.cliffs.ramps().iter().map(|ramp| hots_formats::cliffs::Slope {
        way: ramp.way, high: ramp.high, low: ramp.low, boxes: ramp.boxes().map(|one| (one.at, one.across, one.along)), set: sets[usize::from(ramp.is_made)].to_owned(),
        corners: ramp.corners().collect(), cells: ramp.cells().map(|(at, far, is_way)| (at, ramp.level(far, is_way), is_way)).collect(), under: ramp.under().into_iter().collect(),
    }).collect();
    hots_formats::cliffs::raise(members, &walls, &slopes)?;
    Ok(())
}
/// What makes the project's ground of a map's members, None: it is the map's own.
pub(super) fn shape_of(project: &Project, told: Told) -> Option<crate::engine_training::Shape> {
    // one's own always has a minimap of its own to write
    if Source::of(project).is_plain() && project.own.is_none() {
        return None;
    }
    let project = project.clone();
    Some(Box::new(move |members: &mut Vec<Member>| {
        let cast = cast_of(&project, members)?;
        lay(&project, &cast, members)?;
        let new = painting::new_entries(&cast.paint, members)?;
        repaint::repaint(members, |block| cast.paint.coat(block).map(|coat| coat.points()), cast.paint.textures(), &new)?;
        members.extend(super::own_ground::members_of(&project)?);
        if let Some(by) = project.pattern {
            repaint::stretch(members, by.real() as f32)?;
        }
        let pools: Vec<_> = cast.pools.iter().map(|pool| hots_formats::rewater::Pool { look: pool.water.clone(), height: pool.surface.real() as f32, blocks: pool.blocks.clone() }).collect();
        hots_formats::rewater::rewater(members, &pools)?;
        let picture = super::fresh::minimap_of(&project);
        let sum = super::fresh::sum_of(&picture);
        if let Some(own) = &project.own {
            hots_formats::arena::put_sides(members, own.square().map(|side| side as u32), &crate::engine_training::sides_of(own, project.lanes()));
            if let Some((size, pixels)) = picture {
                hots_formats::arena::put_picture(members, size, &pixels);
            }
        }
        if let Some(member) = members.iter_mut().find(|member| member.name.eq_ignore_ascii_case("MapScript.galaxy")) {
            hots_formats::scene_script::add_own(&mut member.bytes, &project.script)?;
        }
        if let Ok(mut told) = told.lock() {
            *told = Some((cast, sum));
        }
        Ok(())
    }))
}

impl Editor {
    /// After every change of the ground's work: what the map will be, and whether it is that already.
    pub(super) fn look_at_the_draft(&mut self) {
        let source = Source::of(&self.project);
        self.is_off = source != self.lining.built_of;
        self.lining.waits = false;
        self.grown_over = true;
        if !self.is_off && source.areas.is_empty() {
            self.lining.cast = self.lining.built.clone();
            return;
        }
        let levels = crate::engine_training::levels_of(&self.project.ground);
        // before the map's file was read there is no cliff to stand on
        let level = |x: i32, y: i32| levels.as_ref().and_then(|levels| level_in(levels.0, &levels.1, x, y));
        let plain = |project: &Project| Cast::plain(project, &level);
        if source.lines.is_empty() && source.areas.is_empty() {
            self.lining.cast = plain(&self.project);
            return;
        }
        let ground = if self.land.is_known() { self.ground_paint() } else { None };
        let Some(ground) = ground else {
            (self.lining.cast, self.lining.waits) = (plain(&self.project), true);
            return;
        };
        let begun = Instant::now();
        let names = painting::names_in(&ground, self.project.paint());
        let (land, built) = (&self.land, &self.lining.built);
        let below = |x: i32, y: i32| Some((land.corner(x, y)? * PARTS as f32).round() as i32 - built.height(x, y));
        let ground = Ground { below: &below, sets: &|block| ground.set(block), layer: &|set, name| layer_in(&names, set, name), level: &level };
        let cast = self.lining.caster.cast(&self.project, &ground);
        self.lining.cast = if self.is_off { cast } else { self.lining.built.clone() };
        (self.lining.took, self.lining.cast_at) = (begun.elapsed(), Some(Instant::now()));
    }
    /// What grows in the areas is made again: after every change of the areas, of the lines and of what stands there.
    pub(super) fn grow(&mut self) {
        let (Some(book), true) = (self.book.clone(), self.project.areas().next().is_some() || self.project.all_things().count() > self.project.len()) else { return };
        if self.lining.waits || !self.land.is_known() {
            return;
        }
        let caster = std::mem::take(&mut self.lining.caster);
        let places = Places::of(self);
        let is_bottomless = crate::engine_training::levels_of(&self.project.ground).is_some_and(|levels| cliffs::is_bottomless(&levels.2));
        let changes = self.project.grow(&book.kinds, &caster, &|at, radius| !caster.is_covered(at, radius.min(1.5)) && !(is_bottomless && caster.is_over_a_pit(at)) && places.is_open(at, radius));
        self.lining.caster = caster;
        if !changes.is_empty() {
            self.wishes.extend(hots_map_project::wishes(&changes));
        }
    }
    /// The same while a line is dragged: not more often than the pictures can take it.
    pub(super) fn look_soon(&mut self) {
        self.lining.waits = true;
        self.go_on_with_the_lines();
    }
    pub(super) fn go_on_with_the_lines(&mut self) {
        let lining = &self.lining;
        if lining.waits && lining.cast_at.is_none_or(|at| at.elapsed() > lining.took * 3) && self.land.is_known() {
            self.look_at_the_draft();
        }
    }
    /// The map is another one: everything about the last one is forgotten.
    pub(super) fn wait_for_the_land(&mut self) {
        self.lining.waits = true;
    }
    /// A place of the map that a line covers.
    pub(super) fn is_under_a_line(&self, at: At, radius: f64) -> bool {
        self.lining.caster.is_covered(at, radius)
    }

    /// A brush begins where a line lies: what it does is seen only when the line is gone from there.
    pub(super) fn tell_of_the_line(&mut self, at: At) {
        if self.is_under_a_line(at, 0.0) {
            self.say("Здесь лежит дорога или река: кисть работает под ней. Чтобы править саму дорогу, нажмите «Сделать землёй» (F)");
        }
    }

    /// The texture a new one gets: the first of the map's list that is made of what such a line is.
    fn usual(&mut self, stuffs: &[&str]) -> String {
        let slots = self.slots();
        let of = |stuff: &&str| slots.iter().find(|slot| slot.stuff == *stuff).map(|slot| slot.name.clone());
        stuffs.iter().find_map(of).or_else(|| self.texture_in_hand()).unwrap_or_default()
    }
    /// How the next line of the kind in hand will be; its textures are of this map's list.
    pub(super) fn sample(&mut self) -> Option<Line> {
        let course = self.lining.hand.kind.course()?;
        let k = usize::from(course == Course::River);
        let names: Vec<String> = self.slots().into_iter().map(|slot| slot.name).collect();
        let lost = |name: &str| !name.is_empty() && !names.is_empty() && !names.iter().any(|one| one.eq_ignore_ascii_case(name));
        let now = &self.lining.hand.samples[k];
        let (texture, shore) = ((now.texture.is_empty() && !self.lining.hand.is_set[k]) || lost(&now.texture), lost(&now.shore));
        if texture && !names.is_empty() {
            let usual = self.usual(if course == Course::Road { &["Земля", "Песок", "Камень"] } else { &["Песок", "Земля", "Камень"] });
            self.lining.hand.samples[k].texture = usual;
        }
        if shore {
            self.lining.hand.samples[k].shore.clear();
        }
        Some(Line { symmetry: self.project.symmetry, points: Vec::new(), ..self.lining.hand.samples[k].clone() })
    }
    /// What the panel shows and changes: the chosen line, or how the next one will be.
    pub(super) fn line_in_hand(&mut self) -> Option<Line> {
        match self.lining.hand.chosen.and_then(|id| self.project.line(id)) {
            Some(line) => Some(line.clone()),
            None => self.sample(),
        }
    }
    /// The panel has changed it. `is_held`: a slider is still being drawn; all of that is one step.
    pub(super) fn tune(&mut self, new: Line, is_held: bool) {
        match self.lining.hand.chosen {
            Some(id) => {
                let Some(now) = self.project.line(id).cloned() else { return };
                if now != new {
                    self.lining.hand.tuned.get_or_insert((id, now));
                    self.project.bend(id, Some(new));
                    self.look_soon();
                }
                if !is_held {
                    self.tuned();
                }
            }
            None => {
                let k = usize::from(new.course == Course::River);
                let hand = &mut self.lining.hand;
                hand.is_set[k] |= hand.samples[k].texture != new.texture;
                hand.samples[k] = new;
            }
        }
    }
    fn tuned(&mut self) {
        if let Some((id, was)) = self.lining.hand.tuned.take() {
            let name = format!("{}: вид", name_of(was.course));
            if self.project.bent(id, Some(was), &name) {
                self.look_at_the_draft();
                self.touched();
            }
        }
    }
    /// What is being drawn or dragged has not been.
    pub(super) fn drop_the_line(&mut self) {
        self.tuned();
        self.lining.hand.drawing = None;
        if let Some(pull) = self.lining.hand.pull.take() {
            self.project.bend(pull.id, Some(pull.was));
            self.look_at_the_draft();
        }
    }
    fn bent(&mut self, id: Id, was: Option<Line>, name: &str) {
        if self.project.bent(id, was, name) {
            self.touched();
        }
        self.look_at_the_draft();
        if self.lining.hand.chosen.is_some_and(|id| self.project.line(id).is_none()) {
            self.lining.hand.chosen = None;
        }
    }
    fn end_the_line(&mut self) {
        let Some(mut line) = self.lining.hand.drawing.take() else { return };
        line.points.dedup();
        if line.points.len() < 2 {
            return self.say("Для линии нужны хотя бы две точки");
        }
        self.add_line(line);
        self.lining.hand.kind = Kind::Edit;
    }
    fn add_line(&mut self, line: Line) {
        let (course, texture, points) = (line.course, line.texture.clone(), line.points.clone());
        let id = self.project.new_line(line);
        self.lining.hand.chosen = Some(id);
        self.bent(id, None, name_of(course));
        // a part of the map may have a set without the texture
        if let (Some(ground), false) = (self.ground_paint(), texture.is_empty()) {
            let names = painting::names_in(&ground, self.project.paint());
            let block = |at: &At| at.real().map(|k| (k / f64::from(BLOCK)).floor() as i32);
            if points.iter().filter_map(|at| ground.set(block(at))).any(|set| layer_in(&names, set, &texture).is_none()) {
                self.say("У части карты свой набор текстур: там полоса останется без краски");
            }
        }
    }
    pub(super) fn remove_line(&mut self) {
        let Some(id) = self.lining.hand.chosen.take() else { return };
        self.drop_the_line();
        let was = self.project.line(id).cloned();
        let name = was.as_ref().map_or("", |line| name_of(line.course)).to_lowercase();
        self.project.bend(id, None);
        self.bent(id, was, &format!("Убрать: {name}"));
    }
    /// The road becomes paint and ground one can work on by hand; it cannot be moved any more.
    pub(super) fn bake_line(&mut self) {
        self.drop_the_line();
        let (Some(id), Some(ground), true) = (self.lining.hand.chosen, self.ground_paint(), self.land.is_known()) else { return };
        let names = painting::names_in(&ground, self.project.paint());
        let (land, built, levels) = (&self.land, &self.lining.built, crate::engine_training::levels_of(&self.project.ground));
        let below = |x: i32, y: i32| Some((land.corner(x, y)? * PARTS as f32).round() as i32 - built.height(x, y));
        let level = |x: i32, y: i32| levels.as_ref().and_then(|levels| level_in(levels.0, &levels.1, x, y));
        let alone = Caster::alone(&self.project, &Ground { below: &below, sets: &|block| ground.set(block), layer: &|set, name| layer_in(&names, set, name), level: &level }, id);
        if self.project.bake(id, &alone, "Дорога стала землёй") {
            self.lining.hand.chosen = None;
            self.look_at_the_draft();
            self.touched();
        }
    }
    fn shift_line(&mut self, by: At) {
        if let Some((id, was)) = self.lining.hand.chosen.and_then(|id| Some((id, self.project.line(id)?.clone()))) {
            self.project.bend(id, Some(was.moved(by)));
            let name = format!("Сдвинуть: {}", name_of(was.course).to_lowercase());
            self.bent(id, Some(was), &name);
        }
    }

    /// The line at a place, and whether that is its other side.
    fn line_at(&self, at: At) -> Option<(Id, bool)> {
        if self.layers.is_away(super::layers::Layer::Lines) {
            return None;
        }
        let near = |line: &Line, at: At| line.from(at).map(|(far, _)| far).filter(|far| *far <= line.width.real() / 2.0 + 0.4);
        let all = self.project.lines().flat_map(|(id, line)| {
            let other = (line.symmetry != Symmetry::None).then(|| near(line, line.symmetry.place(at, self.project.middle))).flatten();
            [near(line, at).map(|far| (far, id, false)), other.map(|far| (far, id, true))]
        });
        // of a road over a river the road is taken
        let is_river = |id: Id| self.project.line(id).is_some_and(|line| line.course == Course::River);
        all.flatten().min_by(|a, b| is_river(a.1).cmp(&is_river(b.1)).then(a.0.total_cmp(&b.0))).map(|(_, id, is_other)| (id, is_other))
    }
    /// The point of the chosen line under the pointer.
    fn point_at(&self, eye: &Eye, at: Pos2) -> Option<(usize, bool)> {
        let line = self.lining.hand.chosen.and_then(|id| self.project.line(id))?;
        let far = |place: At| {
            let [x, y] = place.real().map(|k| k as f32);
            Some(eye.at([x, y, self.draft([x, y])?])?.distance(at))
        };
        let own = line.points.iter().enumerate().filter_map(|(k, place)| Some((far(*place)?, k, false)));
        let other = line.points.iter().enumerate().filter(|_| line.symmetry != Symmetry::None).filter_map(|(k, place)| Some((far(line.symmetry.place(*place, self.project.middle))?, k, true)));
        own.chain(other).filter(|one| one.0 <= NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, k, is_other)| (k, is_other))
    }

    /// The pointer while lines are drawn.
    pub(super) fn line_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, down, twice, alt, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.primary_down(), pointer.button_double_clicked(egui::PointerButton::Primary), input.modifiers.alt, pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let here = if self.lining.hand.pull.is_some() { latest } else { hover };
        self.under.ground = here.and_then(|at| self.meets(&eye, at));
        if self.going != Going::Edited || !self.land.is_known() || self.ground_paint().is_none() {
            return self.drop_the_line();
        }
        let (free, at) = (self.under.at(), self.under.at().map(|at| self.caught(at, alt, &[]).0));
        if right && hover.is_some() {
            match self.lining.hand.drawing.as_ref().map(|line| line.points.len()) {
                Some(2..) => self.end_the_line(),
                Some(_) => self.lining.hand.drawing = None,
                None if self.lining.hand.pull.is_some() => self.drop_the_line(),
                None => self.let_go(),
            }
            return;
        }
        if let (true, Some(screen), Some(free), Some(at)) = (pressed, hover, free, at) {
            self.press_line(&eye, screen, free, at);
        } else if let (true, Some(at), Kind::Edit) = (twice && hover.is_some(), free, self.lining.hand.kind) {
            self.new_point(&eye, hover, at);
        }
        if let Some(mut pull) = self.lining.hand.pull.take() {
            let symmetry = pull.was.symmetry;
            let own = |at: At| if pull.is_other { symmetry.place(at, self.project.middle) } else { at };
            pull.moves |= latest.is_some_and(|at| at.distance(pull.begun) > 4.0);
            if let (true, Some(free), Some(at)) = (pull.moves, free, at) {
                let mut line = pull.was.clone();
                match pull.point {
                    Some(k) => line.points[k] = own(at),
                    None => line = line.moved(self.caught(own(free).minus(own(pull.from)), alt, &[]).0),
                }
                if self.project.line(pull.id) != Some(&line) {
                    self.project.bend(pull.id, Some(line));
                    self.look_soon();
                }
            }
            if down {
                self.lining.hand.pull = Some(pull);
            } else if pull.moves {
                let name = name_of(pull.was.course);
                let name = if pull.point.is_some() { format!("{name}: точка") } else { format!("Сдвинуть: {}", name.to_lowercase()) };
                self.bent(pull.id, Some(pull.was), &name);
            }
            ui.ctx().request_repaint();
        }
        if let Some(screen) = hover {
            let is_grabbed = self.lining.hand.pull.is_some() || self.lining.hand.drawing.is_none() && self.point_at(&eye, screen).is_some();
            ui.ctx().set_cursor_icon(if is_grabbed { egui::CursorIcon::Move } else if self.lining.hand.kind == Kind::Edit { egui::CursorIcon::Default } else { egui::CursorIcon::Crosshair });
        }
    }
    fn press_line(&mut self, eye: &Eye, screen: Pos2, free: At, at: At) {
        if let Some(line) = &mut self.lining.hand.drawing {
            let near = line.points.last().is_some_and(|last| {
                let [x, y] = last.minus(at).real();
                x.hypot(y) < 0.3
            });
            if near { self.end_the_line() } else { line.points.push(at) }
            return;
        }
        let pull = |editor: &Self, id: Id, point, is_other| Some(Pull { id, was: editor.project.line(id)?.clone(), point, from: free, begun: screen, moves: false, is_other });
        if let (Some(id), Some((k, is_other))) = (self.lining.hand.chosen, self.point_at(eye, screen)) {
            self.lining.hand.pull = pull(self, id, Some(k), is_other);
        } else if self.lining.hand.kind == Kind::Edit {
            let found = self.line_at(free);
            self.lining.hand.chosen = found.map(|one| one.0);
            self.lining.hand.pull = found.and_then(|(id, is_other)| pull(self, id, None, is_other));
        } else if let Some(sample) = self.sample() {
            self.lining.hand.chosen = None;
            self.lining.hand.drawing = Some(Line { points: vec![at], ..sample });
        }
    }
    fn new_point(&mut self, eye: &Eye, screen: Option<Pos2>, at: At) {
        if screen.is_none_or(|screen| self.point_at(eye, screen).is_some()) {
            return;
        }
        let Some((id, is_other)) = self.line_at(at) else { return };
        let Some(was) = self.project.line(id).cloned() else { return };
        let at = if is_other { was.symmetry.place(at, self.project.middle) } else { at };
        let Some((_, next)) = was.from(at) else { return };
        let mut line = was.clone();
        line.points.insert(next.min(line.points.len()), at);
        self.lining.hand.pull = None;
        self.project.bend(id, Some(line));
        self.bent(id, Some(was.clone()), &format!("{}: новая точка", name_of(was.course)));
    }
    /// The keys of the lines. False: it is not one of them.
    pub(super) fn line_key(&mut self, key: egui::Key, shift: bool) -> bool {
        use egui::Key;
        let step = self.project.grid.step.real();
        let is_drawing = self.lining.hand.drawing.is_some();
        match key {
            Key::Enter if is_drawing => self.end_the_line(),
            Key::Backspace if is_drawing => {
                let line = self.lining.hand.drawing.as_mut();
                if line.is_some_and(|line| line.points.pop().is_none() || line.points.is_empty()) {
                    self.lining.hand.drawing = None;
                }
            }
            Key::Escape if is_drawing || self.lining.hand.pull.is_some() => self.drop_the_line(),
            Key::Escape if self.lining.hand.chosen.is_some() => self.lining.hand.chosen = None,
            Key::Delete | Key::Backspace => self.remove_line(),
            Key::OpenBracket | Key::CloseBracket => {
                let Some(mut line) = self.line_in_hand() else { return true };
                let up = if key == Key::CloseBracket { 0.5 } else { -0.5 };
                if shift { line.soft = Fixed::of((line.soft.real() + up).clamp(0.0, 12.0)) } else { line.width = Fixed::of((line.width.real() + up).clamp(1.0, 40.0)) }
                self.tune(line, false);
            }
            Key::ArrowLeft => self.shift_line(At::of(-step, 0.0)),
            Key::ArrowRight => self.shift_line(At::of(step, 0.0)),
            Key::ArrowUp => self.shift_line(At::of(0.0, step)),
            Key::ArrowDown => self.shift_line(At::of(0.0, -step)),
            _ => return false,
        }
        true
    }

    // ---- on the picture

    /// The sides of the lines and the points of the one in hand.
    pub(super) fn line_marks(&self) -> (Vec<(Vec<[f32; 2]>, f32)>, Vec<([f32; 2], bool)>) {
        let (mut ways, mut points) = (Vec::new(), Vec::new());
        let hand = &self.lining.hand;
        let real = |at: At| at.real().map(|k| k as f32);
        let mut show = |line: &Line, is_chosen: bool, strength: f32| {
            let own = line.way();
            let half = line.width.real() / 2.0;
            for side in [half, -half] {
                let edge: Vec<[f64; 2]> = (0..own.len()).map(|k| {
                    let (a, b) = (own[k.saturating_sub(1)], own[(k + 1).min(own.len() - 1)]);
                    let long = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
                    [own[k][0] - (b[1] - a[1]) / long * side, own[k][1] + (b[0] - a[0]) / long * side]
                }).collect();
                if line.symmetry != Symmetry::None {
                    ways.push((edge.iter().map(|[x, y]| real(line.symmetry.place(At::of(*x, *y), self.project.middle))).collect(), strength * 0.5));
                }
                ways.push((edge.into_iter().map(|place| place.map(|k| k as f32)).collect(), strength));
            }
            if is_chosen {
                points.extend(line.points.iter().map(|at| (real(*at), true)));
                if line.symmetry != Symmetry::None {
                    points.extend(line.points.iter().map(|at| (real(line.symmetry.place(*at, self.project.middle)), false)));
                }
            }
        };
        for (id, line) in self.project.lines() {
            let is_chosen = hand.chosen == Some(id);
            show(line, is_chosen, if is_chosen { 1.0 } else { 0.4 });
        }
        if let Some(line) = &hand.drawing {
            let mut line = line.clone();
            line.points.extend(self.under.at().map(|at| self.caught(at, false, &[]).0));
            show(&line, true, 1.0);
        }
        (ways, points)
    }
    /// The water that is not built yet, as a sheet over the draft of its bed.
    pub(super) fn paint_the_water(&self, painter: &Painter, eye: &Eye, is_free: &dyn Fn(Pos2) -> bool) {
        let near = painter.clip_rect().expand(40.0);
        for pool in &self.lining.cast.pools {
            let is_there = |block: &[i32; 2]| self.lining.built.pools.iter().any(|one: &Pool| one.water == pool.water && one.surface == pool.surface && one.blocks.contains(block));
            let surface = pool.surface.real() as f32;
            let [r, g, b] = self.painting.colors.waters.iter().find(|water| water.name == pool.water).map_or([0.06, 0.29, 0.49], |water| water.color).map(|c| ((c * 0.75 + 0.2).min(1.0) * 255.0) as u8);
            let color = Color32::from_rgba_unmultiplied(r, g, b, 150);
            let mut mesh = Mesh::default();
            for [left, bottom] in pool.blocks.iter().filter(|block| !is_there(block)).map(|block| block.map(|k| k * BLOCK)) {
                for (x, y) in (0..BLOCK * BLOCK).map(|k| (left + k % BLOCK, bottom + k / BLOCK)) {
                    let places = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]];
                    let heights = places.map(|[x, y]| self.draft_corner(x, y).unwrap_or(f32::MAX));
                    if heights.iter().sum::<f32>() / 4.0 >= surface {
                        continue;
                    }
                    // at a bank the sheet ends where the ground comes up to it
                    let corners = [0, 1, 2, 3].map(|k| eye.at([places[k][0] as f32, places[k][1] as f32, surface.max(heights[k].min(surface + 1.0))]));
                    let [Some(a), Some(b), Some(c), Some(d)] = corners else { continue };
                    if ![a, b, c, d].iter().all(|at| is_free(*at)) || !near.intersects(Rect::from_points(&[a, b, c, d])) {
                        continue;
                    }
                    let first = mesh.vertices.len() as u32;
                    [a, b, c, d].iter().for_each(|at| mesh.colored_vertex(*at, color));
                    mesh.add_triangle(first, first + 1, first + 2);
                    mesh.add_triangle(first, first + 2, first + 3);
                }
            }
            painter.add(mesh);
        }
    }
    pub(super) fn line_hint(&self) -> String {
        let hand = &self.lining.hand;
        if let Some(line) = &hand.drawing {
            return format!("Точек: {}   Enter — готово   Backspace — убрать последнюю   Esc — бросить", line.points.len());
        }
        let more = Kind::ALL.iter().find(|one| one.0 == hand.kind).map_or("", |one| one.4);
        format!("{more}   [ ] — ширина   Del — убрать")
    }
    pub(super) fn lines_report(&self) -> serde_json::Value {
        let lining = &self.lining;
        let sides = [&lining.cast, &lining.built].map(|cast| serde_json::json!({"land": cast.relief.differs(&Relief::default()).len(), "cliffs": cast.cliffs.cells().filter(|(_, cell)| !cell.is_even()).count(), "paint": cast.paint.coats().count(), "water": cast.pools.iter().map(|pool| pool.blocks.len()).sum::<usize>()}));
        serde_json::json!({
            "kind": format!("{:?}", lining.hand.kind), "chosen": lining.hand.chosen.map(|id| id.0), "drawn": lining.hand.drawing.as_ref().map(|line| line.points.len()), "took_ms": lining.took.as_secs_f32() * 1000.0,
            "all": self.project.lines().map(|(id, line)| serde_json::json!({"id": id.0, "course": line.course, "points": line.points.iter().map(|at| at.real()).collect::<Vec<_>>(), "width": line.width.real(), "texture": line.texture})).collect::<Vec<_>>(),
            "is": sides[0], "built": sides[1],
        })
    }

    // ---- the automation

    /// `engine editor line hand KIND | road, river X Y X Y … | set WHAT VALUE | choose X Y | point K X Y | move DX DY | remove | bake | same`
    pub(super) fn line_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let numbers: Vec<f64> = words.iter().skip(1).filter_map(|word| word.parse().ok()).collect();
        let place = |k: usize| numbers.get(k).zip(numbers.get(k + 1)).map(|(x, y)| At::of(*x, *y)).ok_or("x y");
        if !self.land.is_known() || self.ground_paint().is_none() {
            return Err("the ground is not known yet".into());
        }
        match words[..] {
            ["hand", kind] => {
                self.let_go();
                (self.tool, self.lining.hand.kind) = (Tool::Line, Kind::ALL.iter().find(|one| one.1 == kind).ok_or("road, river, edit")?.0);
            }
            [kind @ ("road" | "river"), ..] => {
                self.lining.hand.kind = if kind == "road" { Kind::Road } else { Kind::River };
                let sample = self.sample().ok_or("no sample")?;
                let points: Vec<At> = numbers.chunks_exact(2).map(|at| At::of(at[0], at[1])).collect();
                if points.len() < 2 {
                    return Err("x y x y".into());
                }
                self.add_line(Line { points, ..sample });
            }
            ["set", what, value] => {
                let mut line = self.line_in_hand().ok_or("which?")?;
                let number = || value.parse::<f64>().map(Fixed::of).map_err(|_| "a number");
                let name = value.trim_matches('-').to_owned();
                match what {
                    "width" => line.width = number()?,
                    "soft" => line.soft = number()?,
                    "rough" => line.rough = number()?,
                    "surface" => line.surface = number()?,
                    "depth" => line.depth = number()?,
                    "texture" => line.texture = name,
                    "shore" => line.shore = name,
                    "water" => line.water = name,
                    "bent" => line.is_bent = value == "yes",
                    "level" => line.is_level = value == "yes",
                    "shut" => line.is_shut = value == "yes",
                    _ => return Err("width, soft, rough, surface, depth, texture, shore, water, bent, level, shut".into()),
                }
                self.tune(line, false);
            }
            ["choose", ..] => self.lining.hand.chosen = Some(self.line_at(place(0)?).ok_or("no line there")?.0),
            ["point", ..] => {
                let (id, k) = (self.lining.hand.chosen.ok_or("none is chosen")?, *numbers.first().ok_or("which?")? as usize);
                let was = self.project.line(id).cloned().ok_or("it is gone")?;
                let mut line = was.clone();
                *line.points.get_mut(k).ok_or("no such point")? = place(1)?;
                self.project.bend(id, Some(line));
                self.bent(id, Some(was), "Точка линии");
            }
            ["move", ..] => self.shift_line(place(0)?),
            ["remove"] => self.remove_line(),
            ["bake"] => self.bake_line(),
            // whether what the editor reckons from the engine's ground is what the thread made from the map's file
            ["same"] => {
                let built = self.lining.built.clone();
                let of = std::mem::take(&mut self.lining.built_of);
                self.look_at_the_draft();
                let now = &self.lining.cast;
                let (mut far, mut many) = (0, 0);
                for [left, bottom, right, top] in now.differs(&built) {
                    for y in bottom..top {
                        for x in left..right {
                            let (is, was) = (now.height(x, y), built.height(x, y));
                            if is != was {
                                many += 1;
                                far = far.max((is - was).abs());
                                if many % 40 == 1 {
                                    println!("LINES {x} {y}: engine {:?}, reckoned {is}, built {was}", self.land.corner(x, y));
                                }
                            }
                        }
                    }
                }
                println!("LINES same {}: {many} corners, up to {far}/256 of a cell, paint {}, water {}", *now == built, now.paint == built.paint, now.pools == built.pools);
                self.lining.built_of = of;
                self.look_at_the_draft();
            }
            ["waters"] => self.painting.colors.waters.iter().for_each(|water| println!("WATER {} «{}» {:?} {}", water.name, water.label, water.color, water.height)),
            _ => return Err("line what?".into()),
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
