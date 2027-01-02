//! The check of a map before it is played: where one can walk, who is where sooner, what one sees from a place, a ruler with the time of the way,
//! and a list of what is wrong (native/hots-map-project/src/check.rs). The ground is the engine's own mesh with the draft over it (hots-formats,
//! walk.rs and sight.rs), reckoned beside the picture after every change.
use super::{land::Eye, lining, overlay::number, solid, tools::Tool, Editor, Going};
use crate::egui::{self, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, RichText, Stroke, Vec2};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_formats::{sight::{Rise, Sight}, walk::{length, Bed, Floor, Reach, Walk, NEAR}};
use hots_map_project::{check::{Finding, Known, Weight}, At, Id, Thing, What};
use hots_play::play::surface::look::{Answer, Ask};
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// c_gameCatalog... (galaxy-abi-98785.json)
const BEHAVIORS: u32 = 13;
const TERRAINS: u32 = 74;
const UNITS: u32 = 83;
/// After a change the map is reckoned anew when it has rested for so long.
const REST: Duration = Duration::from_millis(400);
/// Whoever is sooner by less than so many cells is not sooner.
const EVEN: f64 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shows {
    #[default]
    Nothing,
    /// What is shut.
    Ways,
    /// Which side is there sooner.
    Sooner,
    /// What a hero sees who stands under the pointer.
    Sight,
}
/// How they go and see, as the game's data has it.
#[derive(Clone, Copy, Debug)]
struct Pace {
    hero: f64,
    /// So much faster on a mount: 0.3.
    mount: f64,
    troop: f64,
    radius: f64,
    sight: f64,
    height: f64,
}
/// What was reckoned of a map.
struct Ways {
    walk: Arc<Mutex<Walk>>,
    floor: Arc<Floor>,
    /// The open quarters of its half cells.
    open: Vec<u8>,
    /// From the starts of the sides.
    reach: Option<[Reach; 2]>,
    pace: Pace,
    sight: Option<Sight>,
    square: [f64; 4],
    starts: Option<[At; 2]>,
    took: Duration,
}
impl Ways {
    fn halves(&self) -> [i32; 2] {
        self.floor.size
    }
    fn quarters(&self, [x, y]: [i32; 2]) -> u8 {
        let [wide, high] = self.halves();
        if (0..wide).contains(&x) && (0..high).contains(&y) { self.open[(y * wide + x) as usize] } else { 0 }
    }
    /// So many cells from the start of a side.
    fn far(&self, side: usize, at: At) -> Option<f64> {
        self.reach.as_ref()?[side].to(&self.floor, self.floor.near(at.real(), NEAR)?)
    }
}
/// One way of the ruler.
struct Leg {
    from: At,
    to: At,
    /// None: there is no way.
    way: Option<Option<Vec<[f64; 2]>>>,
    coming: Option<Receiver<Option<Vec<[f64; 2]>>>>,
}
#[derive(Default)]
pub(super) struct Survey {
    pub is_open: bool,
    pub shows: Shows,
    ways: Option<Ways>,
    /// Why there is none.
    trouble: Option<String>,
    coming: Option<Receiver<Result<Ways, String>>>,
    /// The last change of the map the ways know of.
    knows: Option<Instant>,
    is_old: bool,
    found: Vec<Finding>,
    /// The place in the list that was pressed last.
    chosen: Option<usize>,
    legs: Vec<Leg>,
    /// The next press begins another way.
    begins: Option<At>,
    /// For the trials: one looks from there, not from under the pointer.
    pub looks_from: Option<At>,
}
impl Survey {
    pub fn forget(&mut self) {
        (self.ways, self.trouble, self.coming, self.knows, self.is_old) = (None, None, None, None, true);
        (self.legs, self.begins, self.found, self.chosen) = (Vec::new(), None, Vec::new(), None);
    }
    fn is_wanted(&self, tool: Tool) -> bool {
        self.is_open || self.shows != Shows::Nothing || tool == Tool::Measure
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.is_open, "shows": format!("{:?}", self.shows), "is_old": self.is_old, "trouble": self.trouble,
            "ways": self.ways.as_ref().map(|ways| serde_json::json!({
                "halves": ways.halves(), "open": ways.open.iter().filter(|one| **one > 0).count(), "fits": ways.floor.open.iter().filter(|one| **one).count(),
                "pace": format!("{:?}", ways.pace), "sees": ways.sight.is_some(), "starts": ways.starts.map(|starts| starts.map(At::real)), "ms": ways.took.as_millis() as u64,
                "apart": ways.starts.and_then(|starts| ways.far(0, starts[1])),
            })),
            "found": self.found.iter().map(|one| format!("{:?}: {}", one.weight, one.what)).collect::<Vec<_>>(),
            "ruler": self.legs.iter().map(|leg| serde_json::json!({"from": leg.from.real(), "to": leg.to.real(), "known": leg.way.is_some(), "corners": leg.way.iter().flatten().next().map(Vec::len), "far": leg.way.iter().flatten().next().map(|way| length(way))})).collect::<Vec<_>>(),
        })
    }
}
fn seconds(cells: f64, speed: f64) -> String {
    let long = cells / speed.max(0.1);
    if long < 60.0 { format!("{} с", number((long * 10.0).round() / 10.0)) } else { format!("{} мин {:02} с", (long / 60.0) as i32, (long % 60.0) as i32) }
}

struct Order {
    slug: String,
    project: hots_map_project::Project,
    casts: [hots_map_project::Cast; 2],
    is_off: bool,
    shut: HashSet<[i32; 2]>,
    gates: HashSet<[i32; 2]>,
    hero: String,
    starts: Option<[At; 2]>,
}
fn reckon(order: Order, live: &dyn Fn(Vec<Ask>) -> Option<Vec<Answer>>) -> Result<Ways, String> {
    let begun = Instant::now();
    let told = |asks: Vec<Ask>| live(asks).ok_or("движок не ответил");
    let field = |catalog: u32, entry: &str, field: &str| Ask::Field(catalog, entry.to_owned(), field.to_owned());
    let grounds = match told(vec![Ask::Entries(TERRAINS)])?.pop() {
        Some(Answer::List(all)) => all,
        _ => Vec::new(),
    };
    let hero = order.hero.as_str();
    let asks = vec![
        field(UNITS, hero, "Speed"), field(BEHAVIORS, "Mounted", "Modification.UnifiedMoveSpeedFactor"), field(UNITS, "FootmanMinion", "Speed"), field(UNITS, hero, "InnerRadius"),
        field(UNITS, hero, "Sight"), field(UNITS, hero, "VisionHeight"), field(TERRAINS, grounds.first().map_or("", String::as_str), "MinimumVisionCliffLevel"), Ask::Paths, Ask::Sights,
    ];
    let mut all = told(asks)?;
    let (sights, paths) = (all.pop(), all.pop());
    let numbers: Vec<f64> = all.iter().map(|one| if let Answer::Text(text) = one { text.trim().parse().unwrap_or(0.0) } else { 0.0 }).collect();
    let pace = Pace { hero: numbers[0], mount: numbers[1], troop: numbers[2], radius: numbers[3], sight: numbers[4], height: numbers[5] };
    if pace.hero <= 0.0 || pace.troop <= 0.0 || pace.sight <= 0.0 {
        return Err(format!("в данных игры нет скорости или обзора героя {hero}"));
    }
    let (Some(Answer::Bytes(paths)), Some(Answer::Bytes(sights))) = (paths, sights) else { return Err("движок не дал сетку путей".into()) };
    let base = crate::engine_training::base_of(&order.slug).ok_or("земля карты ещё не прочитана")?;
    // so the built map was laid and so the next one will be (lining.rs)
    let laid = |cast: &hots_map_project::Cast| {
        let mut members: Vec<_> = base.iter().map(|one| hots_formats::mpq_write::Member { name: one.name.clone(), bytes: one.bytes.clone() }).collect();
        lining::lay(&order.project, cast, &mut members).map(|()| members)
    };
    let was = laid(&order.casts[0])?;
    let new = if order.is_off { Some(laid(&order.casts[1])?) } else { None };
    let new = new.as_ref().unwrap_or(&was);
    let (bed_was, bed_new) = (Bed::of(&was)?, Bed::of(new)?);
    let mut bed = Bed::over(&paths, &bed_was, &bed_new).ok_or("сетка путей движка не от этой карты")?;
    bed.bare(&bed_new, &order.gates);
    let mut walk = bed.walk(&HashSet::new(), &order.shut);
    let [wide, high] = walk.halves();
    let open = (0..wide * high).map(|k| walk.open_quarters([k % wide, k / wide])).collect();
    let floor = walk.floor(pace.radius);
    let square = walk.playable.map(f64::from);
    let least = numbers[6] as u32;
    let sight = Sight::of(&sights).map(|sight| match (Rise::of(&was, least), Rise::of(new, least)) {
        (Some(was), Some(new)) => sight.over(&was, &new),
        _ => sight,
    });
    let reach = order.starts.map(|starts| starts.map(|at| floor.reach(&[at.real()])));
    Ok(Ways { walk: Arc::new(Mutex::new(walk)), floor: Arc::new(floor), open, reach, pace, sight, square, starts: order.starts, took: begun.elapsed() })
}

impl Editor {
    fn hero_to_measure(&self, engine: &Engine) -> String {
        let of = |id: &Id| self.project.get(*id).and_then(|thing| if let What::Hero(hero) = &thing.what { engine.tactics.unit_of(&hero.name) } else { None });
        self.chosen.iter().find_map(of).or_else(|| self.project.things().find_map(|(id, _)| of(&id))).unwrap_or_else(|| "HeroJaina".to_owned())
    }
    /// Every picture: what the last change has made of the ways.
    pub(super) fn go_on_with_the_check(&mut self, engine: &Engine) {
        if let Some(told) = self.survey.coming.as_ref().map(Receiver::try_recv) {
            match told {
                Ok(Ok(ways)) => {
                    (self.survey.ways, self.survey.trouble, self.survey.coming) = (Some(ways), None, None);
                    self.look_for_faults();
                    for leg in &mut self.survey.legs {
                        (leg.way, leg.coming) = (None, None);
                    }
                }
                Ok(Err(why)) => (self.survey.trouble, self.survey.coming) = (Some(why), None),
                Err(TryRecvError::Disconnected) => (self.survey.trouble, self.survey.coming) = (Some("движок не ответил".into()), None),
                Err(TryRecvError::Empty) => return,
            }
        }
        self.measure();
        if self.changed_at != self.survey.knows {
            self.survey.is_old = true;
        }
        let rests = self.changed_at.is_none_or(|at| at.elapsed() > REST) && self.wishes.is_empty() && self.stand.coming() == 0 && self.drag.is_none();
        if !self.survey.is_old || !self.survey.is_wanted(self.tool) || !rests || self.going != Going::Edited || self.book.is_none() || !self.land.is_known() || !engine.tactics.knows_the_heroes() {
            return;
        }
        let seen = engine.seen();
        // a gate lets its own side through: it is no wall
        let gates = seen.units.iter().filter(|unit| unit.alive).filter_map(|unit| Some((unit, seen.kinds.get(&unit.kind)?))).filter(|(_, kind)| kind.starts_with("TownGate"));
        let gates = gates.flat_map(|(unit, kind)| self.cells(&Thing::unit(kind, unit.player, At::of(unit.at[0].into(), unit.at[1].into()), Default::default()))).collect();
        let is_gate = |thing: &Thing| thing.what.name().starts_with("TownGate");
        let mut shut: HashSet<[i32; 2]> = self.project.things().filter(|(_, thing)| !thing.is_decor() && !is_gate(thing)).flat_map(|(_, thing)| self.cells(thing)).collect();
        if let (Some(library), true) = (&self.browser.library, self.project.grid.ghosts) {
            shut.extend(solid::taken(&self.project, library, &|_| true));
        }
        let hall = |player: u8| {
            let unit = seen.units.iter().find(|unit| unit.player == player && seen.kinds.get(&unit.kind).is_some_and(|kind| kind.starts_with("HallOfStorms")))?;
            Some(At::of(unit.at[0].into(), unit.at[1].into()))
        };
        let starts = self.project.own.as_ref().map(|own| own.starts).or_else(|| Some([hall(11)?, hall(12)?]));
        let order = Order {
            slug: self.project.ground.clone(), project: self.project.clone(), casts: [self.lining.built.clone(), self.lining.cast.clone()], is_off: self.is_off, shut, gates,
            hero: self.hero_to_measure(engine), starts,
        };
        (self.survey.knows, self.survey.is_old) = (self.changed_at, false);
        self.survey.coming = Some(engine_ui::in_the_background(engine, move |shared| Some(reckon(order, &|asks| engine_ui::answers(shared, asks)))));
    }
    fn look_for_faults(&mut self) {
        let (Some(ways), Some(book)) = (&self.survey.ways, &self.book) else { return };
        let is_open = |at: At| ways.floor.near(at.real(), 1.5).is_some();
        let side = |from: At| ways.starts.and_then(|starts| starts.iter().position(|start| *start == from));
        let far = |from: At, to: At| ways.far(side(from)?, to);
        let cells = |thing: &Thing| self.cells(thing);
        let name = |thing: &Thing| book.label(thing.what.name()).to_owned();
        let found = self.project.check(&Known { square: ways.square, is_open: &is_open, far: &far, cells: &cells, name: &name, starts: ways.starts });
        self.survey.chosen = None;
        self.survey.found = found;
    }

    // ---- the ruler

    fn measure(&mut self) {
        let Some(ways) = &self.survey.ways else { return };
        for leg in self.survey.legs.iter_mut().filter(|leg| leg.way.is_none()) {
            match leg.coming.as_ref().map(Receiver::try_recv) {
                Some(Ok(way)) => (leg.way, leg.coming) = (Some(way), None),
                Some(Err(TryRecvError::Empty)) => {}
                _ => {
                    let (walk, floor, from, to) = (ways.walk.clone(), ways.floor.clone(), leg.from.real(), leg.to.real());
                    let (tell, told) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        if let Ok(mut walk) = walk.lock() {
                            let _ = tell.send(walk.way(&floor, from, to));
                        }
                    });
                    leg.coming = Some(told);
                }
            }
        }
    }
    fn measure_to(&mut self, at: At) {
        match self.survey.begins.replace(at) {
            None => self.survey.legs.clear(),
            Some(from) if from == at => {}
            Some(from) => self.survey.legs.push(Leg { from, to: at, way: None, coming: None }),
        }
    }
    pub(super) fn ruler_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, twice, alt) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.button_double_clicked(egui::PointerButton::Primary), input.modifiers.alt)
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        self.under.ground = hover.and_then(|at| self.meets(&eye, at));
        if right && hover.is_some() {
            if self.survey.begins.take().is_none() { self.let_go() }
        } else if twice && hover.is_some() {
            self.survey.begins = None;
        } else if let (true, Some(at)) = (pressed, self.under.at()) {
            self.measure_to(self.caught(at, alt, &[]).0);
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }
    /// Escape, Enter, Backspace while the ruler is in the hand.
    pub(super) fn ruler_key(&mut self, key: egui::Key) -> bool {
        match key {
            egui::Key::Escape | egui::Key::Enter if self.survey.begins.is_some() => self.survey.begins = None,
            egui::Key::Escape if !self.survey.legs.is_empty() => self.survey.legs.clear(),
            egui::Key::Backspace if self.survey.begins.is_some() => {
                let last = self.survey.legs.pop();
                self.survey.begins = last.map(|leg| leg.from);
            }
            _ => return false,
        }
        true
    }
    pub(super) fn ruler_hint(&self) -> String {
        if self.survey.ways.is_none() && self.survey.trouble.is_none() {
            return "Измеряю землю…".to_owned();
        }
        if self.survey.begins.is_some() { "Щёлкните следующую точку   Enter — готово   Backspace — убрать точку" } else { "Щёлкните, откуда мерить   Esc — убрать линейку" }.to_owned()
    }
    fn times(&self, far: f64) -> String {
        let Some(ways) = &self.survey.ways else { return String::new() };
        let pace = ways.pace;
        format!("пешком {} · верхом {} · войска {}", seconds(far, pace.hero), seconds(far, pace.hero * (1.0 + pace.mount)), seconds(far, pace.troop))
    }

    // ---- the picture

    /// Over the ground, under everything else.
    pub(super) fn paint_the_check(&self, painter: &Painter, eye: &Eye, p: &Palette, is_free: &dyn Fn(Pos2) -> bool) {
        let Some(ways) = self.survey.ways.as_ref().filter(|_| self.survey.shows != Shows::Nothing) else { return };
        let [wide, high] = ways.halves().map(|side| side / 2);
        let clip = painter.clip_rect().expand(60.0);
        let row = |y: i32| (0..=wide).map(|x| eye.at([x as f32, y as f32, self.draft_corner(x, y)? + 0.05]).filter(|at| clip.contains(*at) && is_free(*at))).collect::<Vec<Option<Pos2>>>();
        let mut mesh = Mesh::default();
        let mut put = |[a, b, c, d]: [Pos2; 4], color: Color32| {
            let first = mesh.vertices.len() as u32;
            [a, b, c, d].iter().for_each(|at| mesh.colored_vertex(*at, color));
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        };
        let seen: Option<HashSet<[i32; 2]>> = match (self.survey.shows, &ways.sight, self.looks_from()) {
            (Shows::Sight, Some(sight), Some(at)) => Some(sight.seen(at.real(), ways.pace.sight, ways.pace.height).into_iter().collect()),
            _ => None,
        };
        let colour = |half: [i32; 2]| -> Option<Color32> {
            match self.survey.shows {
                Shows::Nothing => None,
                Shows::Ways => match ways.quarters(half) {
                    0 => Some(kit::with_alpha(p.danger, 0.42)),
                    // one can stand there, a hero does not fit in
                    _ if !ways.floor.is_open(half) => Some(kit::with_alpha(p.warning, 0.30)),
                    _ => None,
                },
                Shows::Sooner => {
                    let far = |side: usize| ways.reach.as_ref().and_then(|reach| reach[side].to(&ways.floor, half));
                    match (far(0), far(1)) {
                        (Some(a), Some(b)) if (a - b).abs() < EVEN => Some(kit::with_alpha(p.gold, 0.5)),
                        (Some(a), Some(b)) => Some(kit::with_alpha(if a < b { p.team_blue } else { p.team_red }, 0.14 + 0.3 * ((a - b).abs() / (a + b)) as f32)),
                        (None, None) => None,
                        _ => Some(kit::with_alpha(p.warning, 0.5)),
                    }
                }
                Shows::Sight => seen.as_ref().filter(|seen| seen.contains(&half.map(|k| k.div_euclid(2)))).map(|_| Color32::from_rgba_unmultiplied(255, 244, 190, 64)),
            }
        };
        let mut below = row(0);
        for y in 0..high {
            let above = row(y + 1);
            for x in 0..wide {
                let k = x as usize;
                let (Some(a), Some(b), Some(c), Some(d)) = (below[k], below[k + 1], above[k + 1], above[k]) else { continue };
                let of = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[i, j]| colour([x * 2 + i, y * 2 + j]));
                if of.iter().all(|one| *one == of[0]) {
                    if let Some(one) = of[0] {
                        put([a, b, c, d], one);
                    }
                    continue;
                }
                let at = |i: f32, j: f32| {
                    let (low, up) = (a.lerp(b, i), d.lerp(c, i));
                    low.lerp(up, j)
                };
                for ([i, j], color) in [[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5]].into_iter().zip(of) {
                    if let Some(color) = color {
                        put([at(i, j), at(i + 0.5, j), at(i + 0.5, j + 0.5), at(i, j + 0.5)], color);
                    }
                }
            }
            below = above;
        }
        painter.add(mesh);
    }
    fn looks_from(&self) -> Option<At> {
        self.survey.looks_from.or_else(|| self.under.at())
    }
    /// The ruler, and the finding that was pressed, over everything. `line`, `ring`: over the ground; `at`: a place of it on the screen; `is_free`: no panel there.
    pub(super) fn paint_the_ruler(&self, painter: &Painter, p: &Palette, line: &dyn Fn([f32; 2], [f32; 2], Stroke), ring: &dyn Fn(At, f64, Stroke), at: &dyn Fn([f32; 2]) -> Option<Pos2>, is_free: &dyn Fn(Pos2) -> bool) {
        let real = |place: [f64; 2]| place.map(|k| k as f32);
        if let (Shows::Sight, Some(ways), Some(place)) = (self.survey.shows, &self.survey.ways, self.looks_from()) {
            ring(place, ways.pace.sight, Stroke::new(1.5, kit::with_alpha(Color32::WHITE, 0.7)));
            ring(place, 0.4, Stroke::new(2.0, p.accent));
        }
        if let Some(finding) = self.survey.chosen.and_then(|k| self.survey.found.get(k)).filter(|_| self.survey.is_open) {
            if let Some(place) = finding.at {
                ring(place, 2.5, Stroke::new(3.0, colour_of(p, finding.weight)));
            }
        }
        if self.tool != Tool::Measure {
            return;
        }
        let words = |place: Pos2, text: String, color: Color32| {
            let galley = painter.layout_no_wrap(text, FontId::proportional(13.5), color);
            let right = Align2::LEFT_BOTTOM.anchor_size(place + Vec2::new(12.0, -10.0), galley.size());
            // not under a panel
            let end = right.right_center() + Vec2::new(10.0, 0.0);
            let place = if painter.clip_rect().contains(end) && is_free(end) { right } else { Align2::RIGHT_BOTTOM.anchor_size(place + Vec2::new(-12.0, -10.0), galley.size()) };
            painter.rect_filled(place.expand2(Vec2::new(8.0, 5.0)), 5.0, Color32::from_black_alpha(215));
            painter.galley(place.min, galley, color);
        };
        let mut sum = Some(0.0);
        for leg in &self.survey.legs {
            line(real(leg.from.real()), real(leg.to.real()), Stroke::new(1.0, kit::with_alpha(Color32::WHITE, 0.45)));
            match &leg.way {
                Some(Some(way)) => {
                    way.windows(2).for_each(|two| {
                        // the ground bends between the corners
                        let ([ax, ay], [bx, by]) = (two[0], two[1]);
                        let parts = ((bx - ax).hypot(by - ay) / 2.0).ceil().max(1.0) as i32;
                        let place = |k: i32| real([ax + (bx - ax) * f64::from(k) / f64::from(parts), ay + (by - ay) * f64::from(k) / f64::from(parts)]);
                        (0..parts).for_each(|k| line(place(k), place(k + 1), Stroke::new(3.0, p.accent)));
                    });
                    sum = sum.map(|sum| sum + length(way));
                }
                Some(None) => {
                    line(real(leg.from.real()), real(leg.to.real()), Stroke::new(3.0, p.danger));
                    sum = None;
                }
                None => {}
            }
        }
        for place in self.survey.legs.iter().flat_map(|leg| [leg.from, leg.to]).chain(self.survey.begins) {
            if let Some(at) = at(real(place.real())) {
                painter.circle(at, 5.0, Color32::WHITE, Stroke::new(2.0, p.accent));
            }
        }
        if let (Some(from), Some(to)) = (self.survey.begins, self.under.at()) {
            line(real(from.real()), real(to.real()), Stroke::new(1.5, kit::with_alpha(p.accent, 0.6)));
            if let Some(place) = at(real(to.real())) {
                let [x, y] = to.minus(from).real();
                words(place, format!("{} клеток по прямой", number(x.hypot(y))), Color32::WHITE);
            }
        }
        if let Some((last, place)) = self.survey.legs.last().and_then(|leg| Some((leg, at(real(leg.to.real()))?))) {
            let place = if self.survey.begins.is_some() { place + Vec2::new(0.0, -26.0) } else { place };
            match (sum, last.way.is_some()) {
                (_, false) => words(place, "Считаю путь…".to_owned(), Color32::WHITE),
                (None, _) => words(place, "Прохода нет".to_owned(), p.danger),
                (Some(far), _) => words(place, format!("{} клеток  ·  {}", number(far), self.times(far)), Color32::WHITE),
            }
        }
    }

    // ---- the window

    pub(super) fn check_window(&mut self, context: &egui::Context, engine: &mut Engine) {
        if !self.survey.is_open || self.going == Going::Tried || self.film.is_some() {
            return;
        }
        let mut is_open = true;
        let place = context.content_rect();
        kit::window(icons::LIST_CHECKS, "Проверка карты", "map editor check").open(&mut is_open).default_pos(place.left_top() + Vec2::new(300.0, 130.0)).default_size([390.0, 420.0]).resizable(true).show(context, |ui| {
            let p = kit::pal(ui);
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            ui.label(RichText::new("Показать на земле").size(12.5).color(p.text_secondary));
            let mut shows = self.survey.shows;
            if kit::segmented(ui, "editor-check-shows", &mut shows, &[(Shows::Nothing, "Ничего", None), (Shows::Ways, "Проход", None), (Shows::Sooner, "Кто ближе", None), (Shows::Sight, "Обзор", None)]) {
                self.survey.shows = shows;
            }
            let explained = match shows {
                Shows::Nothing => None,
                Shows::Ways => Some("Красное закрыто. Жёлтое слишком узко для героя."),
                Shows::Sooner => Some("Синее и красное: чья команда придёт раньше от своего старта. Золотое: поровну."),
                Shows::Sight => Some("Светлое видит герой, который стоит под указателем."),
            };
            if let Some(text) = explained {
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(p.text_secondary)).wrap());
            }
            ui.horizontal(|ui| {
                if kit::button(ui, Some(icons::RULER), "Линейка", self.tool == Tool::Measure).on_hover_text("Длина и время пути (L)").clicked() {
                    self.let_go();
                    self.tool = Tool::Measure;
                }
                if self.survey.coming.is_some() || self.survey.is_old {
                    ui.spinner();
                    ui.label(RichText::new("Проверяю…").size(12.5).color(p.text_secondary));
                }
            });
            if let Some(why) = &self.survey.trouble {
                kit::info_bar(ui, p.warning, icons::WARNING, "Проверить не вышло", why);
            }
            ui.separator();
            if self.survey.ways.is_none() {
                return;
            }
            if self.survey.found.is_empty() {
                kit::info_bar(ui, p.success, icons::CHECK_CIRCLE, "Ошибок нет", "Карту можно играть");
                return;
            }
            let mut pressed = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (k, finding) in self.survey.found.iter().enumerate() {
                    let (color, icon) = (colour_of(&p, finding.weight), icon_of(finding.weight));
                    let fill = if self.survey.chosen == Some(k) { kit::with_alpha(p.accent, 0.18) } else { p.control };
                    let shown = egui::Frame::new().fill(fill).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new(icon).size(17.0).color(color));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.add(egui::Label::new(RichText::new(&finding.what).size(13.5).color(p.text)).wrap());
                                ui.add(egui::Label::new(RichText::new(finding.how).size(12.0).color(p.text_secondary)).wrap());
                            });
                        });
                    });
                    let response = shown.response.interact(egui::Sense::click());
                    if finding.at.is_some() && response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Показать на карте").clicked() {
                        pressed = Some(k);
                    }
                }
            });
            if let Some(k) = pressed {
                self.show_the_fault(engine, k);
            }
        });
        self.survey.is_open = is_open;
        if !is_open {
            self.survey.shows = Shows::Nothing;
        }
    }
    fn show_the_fault(&mut self, engine: &mut Engine, k: usize) {
        let Some(finding) = self.survey.found.get(k).cloned() else { return };
        self.survey.chosen = Some(k);
        engine.look_at = finding.at.map(|at| at.real().map(|x| x as f32));
        if !finding.things.is_empty() {
            self.let_go();
            self.chosen = finding.things.into_iter().filter(|id| self.project.get(*id).is_some()).collect();
        }
    }
    /// `engine editor check [open | close | press N | shows ways|sooner|sight|nothing | sight X Y | ruler X Y X Y …]`
    pub(super) fn check_told(&mut self, engine: &mut Engine, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let numbers: Vec<f64> = words.iter().skip(1).filter_map(|word| word.parse().ok()).collect();
        match words[..] {
            [] | ["open"] => self.survey.is_open = true,
            ["close"] => (self.survey.is_open, self.survey.shows, self.survey.looks_from) = (false, Shows::Nothing, None),
            ["press", _] => self.show_the_fault(engine, *numbers.first().ok_or("which?")? as usize),
            ["shows", what] => self.survey.shows = match what { "ways" => Shows::Ways, "sooner" => Shows::Sooner, "sight" => Shows::Sight, _ => Shows::Nothing },
            ["sight", _, _] => (self.survey.shows, self.survey.looks_from) = (Shows::Sight, numbers.first().zip(numbers.get(1)).map(|(x, y)| At::of(*x, *y))),
            ["ruler", ..] => {
                self.let_go();
                (self.tool, self.survey.begins) = (Tool::Measure, None);
                numbers.chunks_exact(2).for_each(|at| self.measure_to(At::of(at[0], at[1])));
                self.survey.begins = None;
            }
            _ => return Err("open, close, press N, shows, sight X Y, ruler X Y X Y".into()),
        }
        Ok(())
    }
    pub(super) fn faults(&self) -> [usize; 2] {
        let count = |is: fn(Weight) -> bool| self.survey.found.iter().filter(|one| is(one.weight)).count();
        [count(|weight| weight != Weight::Note), count(|weight| weight == Weight::Note)]
    }
}
fn colour_of(p: &Palette, weight: Weight) -> Color32 {
    match weight {
        Weight::Breaks => p.danger,
        Weight::Hurts => p.warning,
        Weight::Note => p.accent,
    }
}
fn icon_of(weight: Weight) -> &'static str {
    match weight {
        Weight::Breaks => icons::X_CIRCLE,
        Weight::Hurts => icons::WARNING,
        Weight::Note => icons::INFO,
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
