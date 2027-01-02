//! What the pointer and the keys do to the map.
use super::gizmo::Part;
use super::land::Eye;
use super::{book::Sort, Editor, Going, Side};
use crate::egui::{self, Key, Pos2, Rect, Vec2};
use crate::engine_view::Engine;
use crate::{CameraMode, NativeApp};
use hots_map_project::joints::{line, Pose};
use hots_map_project::{other_side, same, Angle, At, Camp, CampKind, Clip, Decor, Fixed, Grid, Hero, Id, Symmetry, Thing, What, MOST_CAMPS};
use hots_play::play::surface::look::{Answer, Ask};
use std::collections::HashSet;

/// So many points the pointer goes before a press is a drag.
const STARTS: f32 = 4.0;
/// So near, in cells, another thing's line is caught.
const REACH: f64 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tool {
    #[default]
    Choose,
    Move,
    Turn,
    Put,
    /// The brush over the ground (relief.rs).
    Land,
    /// The textures of the ground (painting.rs).
    Paint,
    /// Roads and rivers (lining.rs).
    Line,
    /// Decorations by a brush (strewing.rs).
    Strew,
    /// Forests, mountains, swamps, villages (areas.rs).
    Area,
    /// Where the sides begin and the troops go (marks.rs).
    Mark,
    /// How far it is and how long one goes (check.rs).
    Measure,
    /// A piece of the map with its ground (pieces.rs).
    Piece,
}
/// What the engine sees under the pointer.
#[derive(Default)]
pub(super) struct Under {
    asked: Option<u64>,
    pub ground: Option<[f32; 3]>,
    units: Vec<u32>,
}
impl Under {
    pub fn at(&self) -> Option<At> {
        self.ground.map(at)
    }
}
/// He turns to a place, by whole fives of degrees.
pub(super) fn look(guard: &mut hots_map_project::Guard, to: At) {
    let [x, y] = to.minus(guard.at).real();
    if x.hypot(y) > 0.1 {
        guard.facing = Angle::of((y.atan2(x).to_degrees() / 5.0).round() * 5.0);
    }
}
fn at([x, y, _]: [f32; 3]) -> At {
    At::of(x.into(), y.into())
}
pub(super) struct Press {
    ask: u64,
    at: Pos2,
    adds: bool,
    /// One of the handles of what is chosen (gizmo.rs).
    part: Option<Part>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Way {
    /// `lead`: where the pressed thing stands; the others keep their distance.
    /// `facing`: a decoration that has joined another one turns to it.
    Move { from: At, lead: At, by: At, facing: Option<Angle>, lines: [Option<At>; 2], along: Option<usize> },
    Turn { from: At, middle: At, by: Angle },
    /// So many times as large.
    Size { from: At, middle: At, by: f64 },
    Frame { to: Pos2, adds: bool },
    /// A guard of the chosen camp goes to a place, or looks at one.
    Guard { k: usize, to: At },
    Look { k: usize, to: At },
    /// Pieces of a fence or of rails one after another; a press alone puts the one in the hand at `at`.
    Line { at: At, from: At, to: At, free: bool, more: bool },
}
pub(super) struct Drag {
    pub what: Way,
    pub begun: Pos2,
    pub moves: bool,
    /// Let go: the question for the last place.
    ended: Option<u64>,
}

impl Editor {
    pub(super) fn let_go(&mut self) {
        self.drop_all();
        self.lining.hand.chosen = None;
        self.areas.chosen = None;
        (self.tool, self.hand, self.picked, self.press, self.drag) = (Tool::Choose, Clip::default(), None, None, None);
    }
    /// What the hand has begun on the ground has not been.
    pub(super) fn drop_all(&mut self) {
        // this one is finished: only its own button takes it back
        self.settle_the_whole();
        self.drop_the_stroke();
        self.drop_the_drawing();
        self.drop_the_line();
        self.drop_the_strewing();
        self.drop_the_area();
        self.drop_the_mark();
    }
    /// Where a thing put there is caught, and what led it.
    pub(super) fn caught(&self, at: At, free: bool, without: &[Id]) -> (At, [Option<At>; 2]) {
        if free || !self.project.grid.on {
            return (at, [None; 2]);
        }
        let others = self.project.things().filter(|(id, _)| !without.contains(id)).map(|(_, thing)| thing.at);
        let (lined, by) = self.project.grid.in_line(at, others, Fixed::of(REACH));
        let placed = self.project.grid.place(at);
        (At { x: if by[0].is_some() { lined.x } else { placed.x }, y: if by[1].is_some() { lined.y } else { placed.y } }, by)
    }
    pub(super) fn thing_at(&self, at: At, units: &[u32]) -> Option<Id> {
        let reached = |id: &Id| self.project.get(*id).is_none_or(|thing| !self.is_out_of_reach(*id, thing));
        if let Some(id) = units.iter().filter_map(|unit| self.stand.thing(*unit)).find(reached) {
            return Some(id);
        }
        let book = self.book.as_ref()?;
        let [x, y] = at.real();
        let far = |thing: &Thing| {
            let [a, b] = thing.at.real();
            (x - a).hypot(y - b)
        };
        let covers = |thing: &Thing| {
            if let What::Camp(camp) = &thing.what {
                return far(thing) <= camp.radius.real();
            }
            let ground = book.kinds.get(thing.what.name()).map_or(&[][..], |kind| &kind.ground);
            let [a, b] = thing.at.real();
            let on = |cell: &[i32; 2]| (x - a - f64::from(cell[0]) / 2.0).abs() <= 0.5 && (y - b - f64::from(cell[1]) / 2.0).abs() <= 0.5;
            if ground.is_empty() { far(thing) <= f64::from(book.radius(thing.what.name()).unwrap_or(0.0)).max(0.6) } else { ground.iter().any(on) }
        };
        self.project.things().filter(|(id, thing)| covers(thing) && !self.is_out_of_reach(*id, thing)).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|(id, _)| id)
    }
    /// What the chosen ones turn about.
    pub(super) fn middle(&self) -> Option<At> {
        match self.chosen[..] {
            [one] => self.project.get(one).map(|thing| thing.at),
            _ => Clip::middle(&self.project, &self.chosen),
        }
    }
    /// How far those can be turned at once, in degrees.
    fn turn_step(&self, things: &[Thing], free: bool) -> f64 {
        let step = Angle::of(if free || !self.project.grid.on { 1.0 } else { self.project.grid.turn.real() });
        self.book.as_ref().map_or(step, |book| book.kinds.step(things.iter().map(|thing| thing.what.name()), step)).degrees()
    }
    pub(super) fn chosen_things(&self) -> Vec<Thing> {
        self.chosen.iter().filter_map(|id| self.project.get(*id)).cloned().collect()
    }

    // ---- edits

    pub(super) fn shift(&mut self, by: At) {
        let (Some(book), ids) = (self.book.clone(), self.chosen.clone()) else { return };
        let changes = self.project.shift(&book.kinds, &ids, by);
        self.changed(changes);
    }
    /// The chosen ones where they were dragged: one alone is joined to its like, or stands on what is under it.
    fn move_there(&mut self, by: At, facing: Option<Angle>) {
        let moved = match self.chosen_things()[..] {
            [ref one] if !one.is_unit() && !one.is_camp() => Some(self.set_down(one, one.at.plus(by), &self.chosen)),
            _ => None,
        };
        let is_same = |new: &Thing| self.project.get(self.chosen[0]).is_some_and(|old| old.what == new.what);
        let Some(new) = moved.filter(|new| facing.is_some() || !is_same(new)) else { return self.shift(by) };
        let (Some(book), ids) = (self.book.clone(), self.chosen.clone()) else { return };
        let name = if facing.is_some() { "Пристыковать" } else { "Поставить на предмет" };
        let changes = self.project.change(&book.kinds, name, &ids, |thing| {
            (thing.at, thing.facing) = (new.at, facing.unwrap_or(new.facing));
            thing.what = new.what.clone();
        });
        self.changed(changes);
    }
    pub(super) fn turn(&mut self, by: Angle) {
        let (Some(book), Some(middle), ids) = (self.book.clone(), self.middle(), self.chosen.clone()) else { return };
        let changes = self.project.turn(&book.kinds, &ids, by, middle);
        self.changed(changes);
    }
    pub(super) fn change(&mut self, name: &str, how: impl Fn(&mut Thing)) {
        let (Some(book), ids) = (self.book.clone(), self.chosen.clone()) else { return };
        let changes = self.project.change(&book.kinds, name, &ids, how);
        self.changed(changes);
    }
    pub(super) fn remove(&mut self) {
        let (Some(book), ids) = (self.book.clone(), std::mem::take(&mut self.chosen)) else { return };
        let changes = self.project.remove(&book.kinds, &ids);
        self.changed(changes);
    }
    pub(super) fn pairs(&mut self, joined: bool) {
        let (Some(book), ids) = (self.book.clone(), self.chosen.clone()) else { return };
        let changes = if joined { self.project.join(&book.kinds, &ids) } else { self.project.part(&book.kinds, &ids) };
        self.changed(changes);
    }
    pub(super) fn undo(&mut self) {
        self.drop_all();
        let changes = self.project.undo();
        self.went(changes);
    }
    pub(super) fn redo(&mut self) {
        self.drop_all();
        let changes = self.project.redo();
        self.went(changes);
    }
    pub(super) fn go_to(&mut self, done: usize) {
        self.drop_all();
        let changes = self.project.go_to(done);
        self.went(changes);
    }

    /// Through the history: a step may have been one of the ground alone.
    fn went(&mut self, changes: Vec<hots_map_project::Change>) {
        self.changed(changes);
        self.look_at_the_draft();
        self.touched();
    }

    // ---- the hand

    /// One of the palette's comes into the hand.
    pub(super) fn pick(&mut self, name: &str) {
        let Some(book) = self.book.clone() else { return };
        let facing = book.kinds.get(name).map_or(Angle::of(270.0), |kind| kind.facing);
        let is_hero = book.entries.iter().any(|entry| entry.sort == Sort::Heroes && entry.name == name);
        if is_hero && self.side == Side::Nobody {
            self.side = Side::Blue;
        }
        let owner = self.owner_of(name);
        let thing = if is_hero {
            Thing::hero(Hero { name: name.to_owned(), level: 1, ..Default::default() }, *self.side.heroes().start(), At::default(), facing)
        } else {
            Thing::unit(name, owner, At::default(), facing)
        };
        self.hold(name, thing);
    }
    /// What only bars the way is nobody's, as on the game's own maps.
    fn owner_of(&self, name: &str) -> u8 {
        let is_critter = self.book.as_ref().and_then(|book| book.sort(name)) == Some(Sort::Critters);
        let is_mechanic = hots_map_project::role::MECHANICS.iter().any(|one| one.0 == name);
        if is_critter || is_mechanic || self.is_unseen(name) { Side::Nobody.troops() } else { self.side.troops() }
    }
    pub(super) fn is_unseen(&self, name: &str) -> bool {
        self.browser.library.as_ref().and_then(|library| library.entry(name)).is_some_and(|entry| entry.unseen)
    }
    /// A decoration comes into the hand: its name in the data and which of its models.
    pub(super) fn pick_decor(&mut self, name: &str, variation: u16, scale: f64) {
        self.hold(name, Thing::decor(Decor { name: name.to_owned(), variation, scale: Fixed::of(scale), height: Fixed(0), solid: None }, At::default(), Angle::default()));
        // the look is the one the user pressed; the next ones are chance's
        self.vary_the_hand(super::vary::Varied { look: false, ..self.varied });
    }
    pub(super) fn pick_camp(&mut self, kind: CampKind) {
        self.hold(kind.name(), Thing::camp(Camp::new(kind), At::default(), Angle::of(270.0)));
    }
    fn hold(&mut self, name: &str, thing: Thing) {
        (self.tool, self.hand, self.picked, self.drag) = (Tool::Put, Clip::one(thing), Some(name.to_owned()), None);
    }
    /// The palette's side was changed: what comes from there changes with it.
    pub(super) fn take_side(&mut self, side: Side) {
        self.side = side;
        let has_side = self.hand.at(At::default()).first().is_some_and(Thing::is_unit);
        if let Some(name) = self.picked.clone().filter(|_| self.tool == Tool::Put && has_side) {
            let turned = self.hand.at(At::default()).first().map(|thing| (thing.what.clone(), thing.facing));
            self.pick(&name);
            if let Some((What::Unit(name), facing)) = turned {
                self.hand = Clip::one(Thing::unit(&name, self.owner_of(&name), At::default(), facing));
            }
        }
    }
    /// The same as this one, to put more of it.
    pub(super) fn take_like(&mut self, id: Id) {
        let Some(thing) = self.project.get(id).cloned() else { return };
        self.side = Side::of(thing.player);
        self.picked = Some(thing.what.name().to_owned());
        (self.tool, self.hand) = (Tool::Put, Clip::one(thing));
    }
    /// Every hero belongs to a player of his own: the first of the side that has none.
    fn with_players(&self, things: Vec<Thing>) -> (Vec<Thing>, usize) {
        let mut taken: HashSet<u8> = self.project.things().filter(|(_, thing)| matches!(thing.what, What::Hero(_))).map(|(_, thing)| thing.player).collect();
        let before = things.len();
        let kept: Vec<Thing> = things.into_iter().filter_map(|mut thing| {
            if matches!(thing.what, What::Hero(_)) {
                let twice = self.project.symmetry != Symmetry::None;
                let is_free = |player: &u8| !taken.contains(player) && !(twice && taken.contains(&other_side(*player)));
                thing.player = Side::of(thing.player).heroes().find(is_free)?;
                taken.insert(thing.player);
                if twice {
                    taken.insert(other_side(thing.player));
                }
            }
            Some(thing)
        }).collect();
        let lost = before - kept.len();
        (kept, lost)
    }
    /// What the hand would put there: a decoration alone joins the end of another of its set, the rest is caught by the grid.
    pub(super) fn in_hand(&self, at: At, free: bool) -> (Vec<Thing>, [Option<At>; 2]) {
        if let ([one], false) = (&self.hand.at(at)[..], free) {
            if let Some((at, facing)) = self.joint_for(one, at) {
                return (vec![Thing { facing, ..self.set_down(one, at, &[]) }], [None; 2]);
            }
            // on a table there is no grid
            if self.height_there(one, at, &[]).is_some() {
                return (vec![self.set_down(one, at, &[])], [None; 2]);
            }
        }
        let (at, lines) = self.caught(at, free, &[]);
        (self.hand.at(at), lines)
    }
    pub(super) fn put_there(&mut self, at: At, free: bool, more: bool) {
        self.put_all(self.in_hand(at, free).0, more);
    }
    /// What is in the hand is put just there. `more`: the hand keeps it.
    pub(super) fn put(&mut self, at: At, more: bool) {
        self.put_all(self.hand.at(at), more);
    }
    fn put_all(&mut self, things: Vec<Thing>, more: bool) {
        let Some(book) = self.book.clone() else { return };
        let (things, lost) = self.with_players(things);
        if lost > 0 {
            self.say("У этой стороны уже пять героев: сначала уберите одного");
        }
        let new = things.iter().filter(|thing| thing.is_camp()).count() * if self.project.symmetry == Symmetry::None { 1 } else { 2 };
        if new > 0 && new + self.project.things().filter(|(_, thing)| thing.is_camp()).count() > MOST_CAMPS {
            self.say(format!("На карте может быть не больше {MOST_CAMPS} лагерей"));
            return;
        }
        if !things.is_empty() {
            // where the hand's own middle came to
            let middle = things[0].at.minus(self.hand.at(At::default()).first().map_or(At::default(), |one| one.at));
            let (changes, ids) = self.project.put(&book.kinds, things);
            self.changed(changes);
            self.bring_the_rules(middle, &ids);
            self.chosen = ids;
        }
        if more {
            self.vary_the_hand(self.varied);
        } else {
            self.let_go();
        }
    }
    /// The chosen ones as a text: another client can take them too.
    pub(super) fn copy(&mut self) -> Option<String> {
        let clip = Clip::of(&self.project, &self.chosen);
        if clip.is_empty() {
            return None;
        }
        let text = serde_json::to_string(&clip).ok();
        self.say(format!("Скопировано: {}", self.chosen.len()));
        (self.hand, self.picked) = (clip, None);
        text
    }
    pub(super) fn paste(&mut self, text: &str) {
        match serde_json::from_str::<Clip>(text) {
            Ok(clip) if !clip.is_empty() => (self.hand, self.picked, self.tool, self.drag) = (clip, None, Tool::Put, None),
            _ => self.say("В буфере обмена нет предметов карты"),
        }
    }
    pub(super) fn again_beside(&mut self) {
        let clip = Clip::of(&self.project, &self.chosen);
        let Some(middle) = Clip::middle(&self.project, &self.chosen).filter(|_| !clip.is_empty()) else { return };
        let step = self.project.grid.step.real().max(1.0) * 2.0;
        let held = std::mem::replace(&mut self.hand, clip);
        let tool = self.tool;
        self.put(middle.plus(At::of(step, -step)), true);
        (self.hand, self.tool) = (held, tool);
    }
    pub(super) fn turn_what_is_held(&mut self, steps: i32, free: bool) {
        let Some(book) = self.book.clone().filter(|_| steps != 0) else { return };
        if self.tool == Tool::Put {
            let by = self.turn_step(&self.hand.at(At::default()), free) * f64::from(steps);
            self.hand.turn(&book.kinds, Angle::of(by));
        } else if !self.chosen.is_empty() {
            let by = self.turn_step(&self.chosen_things(), free) * f64::from(steps);
            self.turn(Angle::of(by));
        }
    }
    fn mirror(&mut self, by: Symmetry) {
        if let Some(book) = self.book.clone().filter(|_| self.tool == Tool::Put) {
            self.hand.mirror(&book.kinds, by);
        }
    }
    pub(super) fn choose_at(&mut self, at: At) {
        self.chosen = self.thing_at(at, &[]).into_iter().collect();
    }

    // ---- keys

    pub(super) fn keys(&mut self, ui: &egui::Ui, app: &mut NativeApp, engine: &Engine) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        let is_tried = self.going == Going::Tried;
        let aims = engine.tactics.aiming.is_some() || engine.tactics.placing.is_some();
        let (mut keys, mut copied, mut pasted, mut wheel) = (Vec::new(), false, None, 0.0);
        ui.input_mut(|input| {
            input.events.retain(|event| {
                match event {
                    egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                        let key = physical_key.unwrap_or(*key);
                        if is_tried && !(key == Key::F5 || key == Key::Escape && !aims) {
                            return true;
                        }
                        keys.push((key, *modifiers));
                    }
                    egui::Event::Copy if !is_tried => copied = true,
                    egui::Event::Cut if !is_tried => keys.push((Key::X, egui::Modifiers::CTRL)),
                    egui::Event::Paste(text) if !is_tried => pasted = Some(text.clone()),
                    egui::Event::MouseWheel { delta, modifiers, .. } if !is_tried && modifiers.alt => wheel += delta.y + delta.x,
                    _ => return true,
                }
                false
            });
            // the rest of the wheel comes smoothly after it, and is not the camera's either
            if wheel != 0.0 {
                self.wheel_until = input.time + 0.5;
            }
            if !is_tried && (input.modifiers.alt || input.time < self.wheel_until) {
                input.smooth_scroll_delta = Vec2::ZERO;
            }
        });
        if std::mem::take(&mut self.tabs) % 2 == 1 {
            app.set_camera_mode(if app.camera == CameraMode::Top { CameraMode::Free } else { CameraMode::Top });
        }
        let mut to_copy = copied;
        if wheel != 0.0 {
            self.turn_what_is_held(if wheel > 0.0 { 1 } else { -1 }, false);
        }
        for (key, held) in keys {
            let step = self.project.grid.step.real();
            match key {
                Key::F5 => self.trial_wanted = Some(!is_tried),
                Key::Escape if is_tried => self.trial_wanted = Some(false),
                Key::Escape if self.is_asking() => self.asks = None,
                Key::Escape | Key::Enter if self.is_pathing() => self.pathing = false,
                Key::Backspace if self.is_pathing() => self.one_place_less(),
                _ if !held.command && self.tool == Tool::Land && self.brush_key(key, held.shift) => {}
                _ if !held.command && self.tool == Tool::Paint && self.pencil_key(key, held.shift) => {}
                _ if !held.command && self.tool == Tool::Line && self.line_key(key, held.shift) => {}
                _ if !held.command && self.tool == Tool::Strew && self.strew_key(key, held.shift) => {}
                _ if !held.command && self.tool == Tool::Area && self.area_key(key, held.shift) => {}
                _ if !held.command && self.tool == Tool::Measure && self.ruler_key(key) => {}
                _ if !held.command && self.tool == Tool::Piece && self.piece_key(key, held.shift) => {}
                Key::Escape if self.menu.take().is_some() || std::mem::take(&mut self.fresh.is_open) || self.maps.take().is_some() => {}
                Key::Escape if self.tool != Tool::Choose || self.drag.is_some() => self.let_go(),
                Key::Escape => self.chosen.clear(),
                Key::Z if held.command && held.shift => self.redo(),
                Key::Z if held.command => self.undo(),
                Key::Y if held.command => self.redo(),
                Key::A if held.command => self.chosen = self.project.things().filter(|(id, thing)| !self.is_out_of_reach(*id, thing)).map(|thing| thing.0).collect(),
                Key::D if held.command => self.again_beside(),
                Key::X if held.command => {
                    to_copy = true;
                }
                Key::B if held.command => self.build_wanted = true,
                Key::S if held.command => {
                    self.write_now();
                    self.say("Карта сохранена");
                }
                _ if held.command => {}
                Key::Q => self.let_go(),
                Key::W => (self.tool, self.drag) = (Tool::Move, None),
                Key::E => (self.tool, self.drag) = (Tool::Turn, None),
                Key::R => {
                    self.let_go();
                    self.tool = Tool::Land;
                }
                Key::T => {
                    self.let_go();
                    self.tool = Tool::Paint;
                }
                Key::F => {
                    self.let_go();
                    self.tool = Tool::Line;
                }
                Key::C => {
                    self.let_go();
                    self.tool = Tool::Area;
                }
                Key::M => {
                    self.let_go();
                    self.tool = Tool::Mark;
                }
                Key::V => {
                    self.let_go();
                    self.tool = Tool::Strew;
                }
                Key::L => {
                    self.let_go();
                    self.tool = Tool::Measure;
                }
                Key::K => {
                    self.let_go();
                    self.tool = Tool::Piece;
                }
                Key::H => {
                    self.survey.is_open ^= true;
                    if !self.survey.is_open {
                        self.survey.shows = Default::default();
                    }
                }
                Key::X => self.mirror(if held.shift { Symmetry::UpDown } else { Symmetry::LeftRight }),
                Key::I => {
                    if let Some(id) = self.under.at().and_then(|at| self.thing_at(at, &self.under.units)) {
                        self.take_like(id);
                    }
                }
                Key::G => {
                    self.project.grid.on ^= true;
                    self.touched();
                }
                Key::Delete | Key::Backspace => self.remove(),
                Key::ArrowLeft => self.shift(At::of(-step, 0.0)),
                Key::ArrowRight => self.shift(At::of(step, 0.0)),
                Key::ArrowUp => self.shift(At::of(0.0, step)),
                Key::ArrowDown => self.shift(At::of(0.0, -step)),
                _ => {}
            }
            if key == Key::X && held.command {
                if let Some(text) = self.copy() {
                    ui.ctx().copy_text(text);
                    self.remove();
                }
                to_copy = false;
            }
        }
        if let Some(text) = to_copy.then(|| self.copy()).flatten() {
            ui.ctx().copy_text(text);
        }
        if let Some(text) = pasted {
            self.paste(&text);
        }
    }

    // ---- the pointer

    pub(super) fn pointer(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, size: Vec2, elsewhere: bool) {
        if self.tool == Tool::Land && self.whole.is_open {
            let eye = super::land::Eye::new(&engine.shared.talk.cameras().shown, whole);
            self.under.ground = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere).and_then(|at| self.meets(&eye, at));
            return;
        }
        if self.tool == Tool::Land {
            return self.brush_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Paint {
            return self.pencil_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Line {
            return self.line_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Strew {
            return self.strew_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Area {
            return self.area_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Mark {
            return self.mark_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Piece {
            return self.piece_on(ui, response, engine, whole, elsewhere);
        }
        if self.tool == Tool::Measure {
            return self.ruler_on(ui, response, engine, whole, elsewhere);
        }
        let ask = |at: Pos2| {
            let part = (at - whole.min) / whole.size();
            engine.ask(Ask::Under([part.x * size.x, part.y * size.y]))
        };
        let (pressed, right, down, twice, held, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.primary_down(), pointer.button_double_clicked(egui::PointerButton::Primary), input.modifiers, pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let here = if self.drag.is_some() { latest } else { hover };
        if let Some(Answer::Under { ground, units }) = self.under.asked.and_then(|ask| engine.told(ask)) {
            self.under = Under { asked: None, ground: ground.or(self.under.ground.filter(|_| self.drag.is_some())), units };
        }
        match here {
            Some(at) if self.under.asked.is_none() => self.under.asked = Some(ask(at)),
            None => (self.under.ground, self.under.units) = (None, Vec::new()),
            _ => {}
        }
        if self.going != Going::Edited || self.book.is_none() {
            (self.press, self.drag) = (None, None);
            return;
        }
        if twice && hover.is_some() && !self.is_pathing() && !self.is_asking() && self.drag.as_ref().is_none_or(|drag| !drag.moves) {
            if let (true, Some((id, _))) = (self.chosen.is_empty() && self.tool == Tool::Choose, self.under.at().and_then(|at| self.area_there(at))) {
                return self.edit_area(id);
            }
            // the second release: the thing under it was chosen by the presses
            if let ([one], Some(book)) = (&self.chosen[..], self.book.clone()) {
                self.chosen = same(&self.project, &book.kinds, *one);
                self.drag = None;
            }
        }
        if let Some(at) = hover.filter(|_| pressed) {
            let part = self.part_at(&Eye::new(&engine.shared.talk.cameras().shown, whole), at);
            self.press = Some(Press { ask: ask(at), at, adds: held.shift, part });
        }
        if self.is_asking() && (right || response.secondary_clicked()) {
            self.asks = None;
        } else if self.is_pathing() && (right || response.secondary_clicked()) {
            self.pathing = false;
        } else if right && hover.is_some() && self.tool != Tool::Choose {
            self.let_go();
        } else if let (Some(screen), Some(at), true) = (hover, self.under.at(), response.secondary_clicked()) {
            let units = self.under.units.clone();
            self.open_menu(screen, at, &units);
        }
        if let Some((ground, units)) = self.press.as_ref().and_then(|press| engine.told(press.ask)).and_then(|answer| if let Answer::Under { ground, units } = answer { Some((ground, units)) } else { None }) {
            if let Some(press) = self.press.take() {
                self.pressed(press, ground.map(at), &units, held.alt);
            }
        }
        self.drag_on(engine, whole, latest, down, held.alt, ask);
        if hover.is_some() {
            ui.ctx().set_cursor_icon(match (self.tool, &self.drag) {
                (_, Some(Drag { what: Way::Move { .. }, .. })) | (Tool::Move, _) => egui::CursorIcon::Move,
                (Tool::Turn, _) => egui::CursorIcon::Alias,
                (Tool::Put, _) => egui::CursorIcon::Crosshair,
                _ => egui::CursorIcon::Default,
            });
        }
    }
    fn pressed(&mut self, press: Press, ground: Option<At>, units: &[u32], free: bool) {
        if self.is_asking() {
            if let Some(at) = ground {
                self.answer(at, units);
            }
            return;
        }
        if self.is_pathing() {
            if let Some(at) = ground {
                self.go_there(self.caught(at, free, &[]).0);
            }
            return;
        }
        self.pathing = false;
        if self.tool == Tool::Put {
            if let Some(at) = ground {
                let from = self.end_near(at).filter(|_| !free).unwrap_or_else(|| self.caught(at, free, &[]).0);
                if self.chain(from, from.plus(At::of(10.0, 0.0))).is_empty() {
                    self.put_there(at, free, press.adds);
                } else {
                    self.drag = Some(Drag { what: Way::Line { at, from, to: from, free, more: press.adds }, begun: press.at, moves: false, ended: None });
                }
            }
            return;
        }
        if let (Some(part), Some(from), Some(middle)) = (press.part, ground, self.middle()) {
            let what = match part {
                Part::Along(k) => Way::Move { from, lead: self.chosen.first().and_then(|id| self.project.get(*id)).map_or(middle, |thing| thing.at), by: At::default(), facing: None, lines: [None; 2], along: Some(k) },
                Part::Turn => Way::Turn { from, middle, by: Angle::default() },
                Part::Size => Way::Size { from, middle, by: 1.0 },
                Part::Guard(k) => Way::Guard { k, to: from },
                Part::Look(k) => Way::Look { k, to: from },
            };
            self.drag = Some(Drag { what, begun: press.at, moves: false, ended: None });
            return;
        }
        let id = ground.and_then(|at| self.thing_at(at, units));
        match id {
            Some(id) if press.adds => match self.chosen.iter().position(|one| *one == id) {
                Some(k) => drop(self.chosen.remove(k)),
                None => self.chosen.push(id),
            },
            Some(id) if !self.chosen.contains(&id) => self.chosen = vec![id],
            _ => {}
        }
        if id.is_some() && !press.adds && self.tool != Tool::Turn {
            self.chosen = self.riders(&self.chosen);
        }
        let what = match (self.tool, id, ground) {
            (Tool::Turn, _, Some(from)) if !self.chosen.is_empty() => self.middle().map(|middle| Way::Turn { from, middle, by: Angle::default() }),
            (_, Some(id), Some(from)) if !press.adds => self.project.get(id).map(|thing| Way::Move { from, lead: thing.at, by: At::default(), facing: None, lines: [None; 2], along: None }),
            (_, None, _) => {
                if !press.adds {
                    self.chosen.clear();
                }
                Some(Way::Frame { to: press.at, adds: press.adds })
            }
            _ => None,
        };
        self.drag = what.map(|what| Drag { what, begun: press.at, moves: false, ended: None });
    }
    fn drag_on(&mut self, engine: &Engine, whole: Rect, latest: Option<Pos2>, down: bool, free: bool, ask: impl Fn(Pos2) -> u64) {
        let Some(mut drag) = self.drag.take() else { return };
        let here = latest.unwrap_or(drag.begun);
        drag.moves |= here.distance(drag.begun) > STARTS;
        if let Way::Frame { to, .. } = &mut drag.what {
            *to = here;
            // what lies in the frame is known to the one who paints (overlay.rs)
            if down { self.drag = Some(drag) } else if drag.moves { self.choose_in_frame(&drag, engine, whole) }
            return;
        }
        if !down && !drag.moves {
            if let Way::Line { at, free, more, .. } = drag.what {
                self.put_there(at, free, more);
            }
            return; // a press alone
        }
        let mut last = self.under.at();
        if !down && drag.ended.is_none() {
            drag.ended = Some(ask(here));
        }
        let told = drag.ended.and_then(|ask| engine.told(ask));
        if let Some(Answer::Under { ground: Some(ground), .. }) = told {
            last = Some(at(ground));
        }
        if let Some(now) = last.filter(|_| drag.moves) {
            match &mut drag.what {
                Way::Move { from, lead, by, facing, lines, along } => {
                    let mut there = lead.plus(now.minus(*from));
                    match along {
                        Some(0) => there.y = lead.y,
                        Some(_) => there.x = lead.x,
                        None => {}
                    }
                    let alone = if let ([one], false, None) = (&self.chosen[..], free, *along) { self.project.get(*one) } else { None };
                    let joint = alone.and_then(|thing| self.joint_for(thing, there));
                    if let Some((place, its)) = joint {
                        (*by, *facing, *lines) = (place.minus(*lead), Some(its), [None; 2]);
                    } else if alone.is_some_and(|thing| self.height_there(thing, there, &self.chosen).is_some()) {
                        (*by, *facing, *lines) = (there.minus(*lead), None, [None; 2]);
                    } else {
                        let (place, led) = self.caught(there, free, &self.chosen);
                        (*by, *facing, *lines) = (place.minus(*lead), None, led);
                        match along {
                            Some(0) => by.y = Fixed(0),
                            Some(_) => by.x = Fixed(0),
                            None => {}
                        }
                    }
                }
                Way::Turn { from, middle, by } => {
                    let angle = |at: At| {
                        let [x, y] = at.minus(*middle).real();
                        y.atan2(x).to_degrees()
                    };
                    let step = self.turn_step(&self.chosen_things(), free);
                    *by = Angle::of(((angle(now) - angle(*from)) / step).round() * step);
                }
                Way::Size { from, middle, by } => {
                    let far = |at: At| {
                        let [x, y] = at.minus(*middle).real();
                        x.hypot(y).max(0.2)
                    };
                    let step = if free { 100.0 } else { 20.0 };
                    *by = ((far(now) / far(*from) * step).round() / step).clamp(0.1, 10.0);
                }
                Way::Line { to, .. } => *to = self.caught(now, free, &[]).0,
                Way::Guard { to, .. } => *to = if free { now } else { Grid { step: Fixed::of(0.5), middles: false, ..self.project.grid }.place(now) },
                Way::Look { to, .. } => *to = now,
                Way::Frame { .. } => {}
            }
        }
        if told.is_none() {
            self.drag = Some(drag);
            return;
        }
        match drag.what {
            Way::Move { by, facing, .. } => self.move_there(by, facing),
            Way::Turn { by, .. } => self.turn(by),
            Way::Size { middle, by, .. } => self.size(middle, by),
            Way::Guard { k, to } => self.guard_changed("Место стража", k, |guard| guard.at = to),
            Way::Look { k, to } => self.guard_changed("Взгляд стража", k, |guard| look(guard, to)),
            Way::Line { from, to, more, .. } => self.put_all(self.chain(from, to), more),
            Way::Frame { .. } => {}
        }
    }
    /// The hand's decoration again and again, end to end, or a wall of what bars the way; empty: it is none of those that are joined, or a bend.
    fn chain(&self, from: At, to: At) -> Vec<Thing> {
        let [one] = &self.hand.at(from)[..] else { return Vec::new() };
        if let (What::Unit(name), Some(book)) = (&one.what, &self.book) {
            let row = if self.is_unseen(name) { book.kinds.row(name, from, to) } else { Vec::new() };
            return row.into_iter().map(|at| Thing { at, ..one.clone() }).collect();
        }
        let What::Decor(decor) = &one.what else { return Vec::new() };
        let Some(piece) = self.browser.library.as_ref().and_then(|library| library.entry(&decor.name)?.piece(decor.variation)) else { return Vec::new() };
        line(piece, from, to, decor.scale.real(), false).into_iter().map(|pose| Thing { at: pose.at, facing: pose.facing, ..one.clone() }).collect()
    }
    /// The end of one that stands and is of the hand's set: a new row goes on from there.
    fn end_near(&self, at: At) -> Option<At> {
        let library = self.browser.library.as_ref()?;
        let piece = |thing: &Thing| if let What::Decor(decor) = &thing.what { Some((library.entry(&decor.name)?.piece(decor.variation)?, decor.scale.real())) } else { None };
        let hand = self.hand.at(at);
        let set = piece(hand.first()?)?.0.set;
        let far = |end: &At| {
            let [x, y] = end.minus(at).real();
            x.hypot(y)
        };
        let ends = self.project.things().filter_map(|(_, thing)| {
            let (piece, scale) = piece(thing)?;
            let pose = Pose::new(thing.at, thing.facing, scale);
            Some(piece.ends.filter(|_| piece.set == set)?.0.map(|end| pose.world(end).at))
        });
        ends.flatten().filter(|end| far(end) <= 0.6).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    /// Where a thing is to be while it is dragged.
    pub(super) fn dragged(&self) -> Vec<Thing> {
        let (Some(book), Some(drag)) = (&self.book, self.drag.as_ref().filter(|drag| drag.moves)) else { return Vec::new() };
        match drag.what {
            Way::Move { by, facing, .. } => {
                if let [one] = &self.chosen_things()[..] {
                    return vec![Thing { facing: facing.unwrap_or(one.facing), ..self.set_down(one, one.at.plus(by), &self.chosen) }];
                }
                self.chosen_things().into_iter().map(|thing| Thing { at: thing.at.plus(by), facing: facing.unwrap_or(thing.facing), ..thing }).collect()
            }
            Way::Turn { middle, by, .. } => {
                let mut clip = Clip::about(&self.project, &self.chosen, middle);
                clip.turn(&book.kinds, by);
                clip.at(middle)
            }
            Way::Size { middle, by, .. } => self.sized(middle, by),
            Way::Guard { k, to } | Way::Look { k, to } => {
                let mut all = self.chosen_things();
                let turns = matches!(drag.what, Way::Look { .. });
                all.iter_mut().for_each(|thing| super::crew::set_guard(thing, k, &|guard| if turns { look(guard, to) } else { guard.at = to }));
                all
            }
            Way::Line { from, to, .. } => self.chain(from, to),
            Way::Frame { .. } => Vec::new(),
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
