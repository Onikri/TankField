//! The brush over the ground. What it does is seen at once as a draft over the engine's picture; the engine itself reads the ground only when a
//! map is opened, so «Собрать» writes the map anew and opens it at the same place.
use super::land::Eye;
use super::tools::Tool;
use super::{Editor, Going};
use crate::egui::{self, Color32, Mesh, Painter, Pos2, Rect};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{cliffs, At, Brush, Does, Fixed, Ledge, Pass, Ramp, Relief, Stroke, Symmetry, HIGHEST, LOWEST, PARTS};
use std::time::Instant;

/// The brush works so many times a second.
const DABS: f32 = 30.0;
const PART: f32 = PARTS as f32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Raise,
    Level,
    Smooth,
    /// Small hills of noise.
    Rough,
    /// Rain and slides.
    Wear,
    Terrace,
    Ridge,
    Crater,
    Step,
    Cliff,
    Ramp,
    Slope,
    Pass,
    Restore,
}
impl Kind {
    pub const ALL: [(Self, &'static str, &'static str, &'static str, &'static str); 14] = [
        (Self::Raise, "raise", "Холм и яма", icons::MOUNTAINS, "Держите кнопку: земля растёт. С Shift опускается"),
        (Self::Level, "level", "Выровнять", icons::EQUALS, "Всё под кистью становится той высоты, с которой начат мазок"),
        (Self::Smooth, "smooth", "Сгладить", icons::WAVES, "Неровности расходятся"),
        (Self::Rough, "rough", "Неровности", icons::WAVE_SAWTOOTH, "Ведите кистью: растут бугры и ямки. С Shift наоборот"),
        (Self::Wear, "wear", "Эрозия", icons::CLOUD_RAIN, "Держите кнопку: дождь прорезает русла, крутое осыпается"),
        (Self::Terrace, "terrace", "Террасы", icons::STEPS, "Склон под кистью становится ровными ступенями"),
        (Self::Ridge, "ridge", "Хребет", icons::TRIANGLE, "Протяните от одного конца до другого. С Shift ущелье"),
        (Self::Crater, "crater", "Кратер", icons::CIRCLE_DASHED, "Щёлкните: чаша с валом вокруг. С Shift курган со рвом"),
        (Self::Step, "step", "Обрыв", icons::STAIRS, "Площадка заданной высоты с крутым краем; по краю не пройти"),
        (Self::Cliff, "cliff", "Утёс", icons::WALL, "Отвесные стены, как на картах игры. Ведите кистью: под ней поднимется плато или откроется провал. С Shift ровная земля"),
        (Self::Ramp, "ramp", "Спуск", icons::LADDER_SIMPLE, "Проход наверх сквозь отвесную стену. Наведите на край скалы и щёлкните. С Shift убрать"),
        (Self::Slope, "slope", "Склон", icons::TREND_UP, "Протяните от подножия до верха: по склону можно ходить"),
        (Self::Pass, "pass", "Проход", icons::PROHIBIT, "Закрыть место для ходьбы. С Shift открыть"),
        (Self::Restore, "restore", "Стереть", icons::ERASER, "Вернуть землю, какой она была"),
    ];
    fn name(self) -> &'static str {
        Self::ALL.iter().find(|one| one.0 == self).map_or("", |one| one.2)
    }
}
pub(super) struct Hand {
    pub kind: Kind,
    /// Cells.
    pub radius: f64,
    /// Of the radius, 0 to 1.
    pub soft: f64,
    /// 0 to 1: how fast it works.
    pub force: f64,
    /// Of a step, in cells: the game's flat ground lies at 8, the ground one walks on goes up to 10.3.
    pub level: f64,
    /// Of a cliff: which of the game's four heights, and whether its walls are laid by hands.
    pub ledge: u8,
    pub is_made: bool,
    /// Of a slope up a cliff: how wide one walks there, in cells.
    pub wide: f64,
    /// Of a ridge, a crater and a step of the terraces, in cells.
    pub tall: f64,
    /// Of the noise: cells from hill to hill.
    pub grain: f64,
    /// Each stroke has a noise of its own.
    seed: u32,
    /// Where it would be made, for the place of the pointer it was reckoned at.
    fits: Vec<Ramp>,
    fits_at: Option<([i32; 2], i32)>,
    going: Option<Work>,
}
impl Default for Hand {
    fn default() -> Self {
        Self { kind: Kind::Raise, radius: 5.0, soft: 0.6, force: 0.4, level: 10.0, ledge: 3, is_made: false, wide: 6.0, tall: 2.0, grain: 5.0, seed: 1, fits: Vec::new(), fits_at: None, going: None }
    }
}
impl Hand {
    pub fn is_down(&self) -> bool {
        self.going.is_some()
    }
}
/// From the press until the button goes up.
struct Work {
    stroke: Stroke,
    from: At,
    /// The height the stroke began at.
    height: i32,
    last: Instant,
    dabs: u32,
}

/// Of a cell with its corners so high, round from the lower left: as if the light came from the upper left, so the shape is seen by its sides.
pub(super) fn light_on([a, b, c, d]: [f32; 4]) -> f32 {
    let (dx, dy) = ((b + c - a - d) / 2.0, (c + d - a - b) / 2.0);
    ((0.75 + 0.45 * dx - 0.45 * dy) / (1.0 + dx * dx + dy * dy).sqrt()).clamp(0.12, 1.0)
}

/// The ground below at a corner of the cells, as the map has it without the user's work: the engine's own less what was built into it. A cliff that is
/// drawn counts as ground: the brush works on what stands there.
pub(super) fn below(land: &super::land::Land, lining: &super::lining::Lining, x: i32, y: i32) -> Option<i32> {
    Some((land.corner(x, y)? * PART).round() as i32 - lining.built.height(x, y) + lining.cast.cliffs.lift(x, y))
}
impl Editor {
    /// How high the ground will be: the engine's, and what has not been built yet.
    pub(super) fn draft(&self, at: [f32; 2]) -> Option<f32> {
        let is = self.land.height(at)?;
        if !self.is_off {
            return Some(is);
        }
        let more = |x: i32, y: i32| (self.lining.cast.height(x, y) - self.lining.built.height(x, y)) as f32 / PART;
        let ([x, y], [u, v]) = (at.map(|k| k.floor() as i32), at.map(|k| k - k.floor()));
        let row = |y: i32| more(x, y) * (1.0 - u) + more(x + 1, y) * u;
        Some(is + row(y) * (1.0 - v) + row(y + 1) * v)
    }
    /// ... at a corner of the cells.
    pub(super) fn draft_corner(&self, x: i32, y: i32) -> Option<f32> {
        Some(self.land.corner(x, y)? + (self.lining.cast.height(x, y) - self.lining.built.height(x, y)) as f32 / PART)
    }
    /// Where the pointer meets the draft.
    pub(super) fn meets(&self, eye: &Eye, at: Pos2) -> Option<[f32; 3]> {
        let (from, way) = eye.ray(at);
        if way[2] > -0.05 {
            return None;
        }
        let far = |z: f32| ((z - from[2]) / way[2]).max(0.0);
        let point = |t: f32| [0, 1, 2].map(|k| from[k] + way[k] * t);
        let is_under = |t: f32| {
            let [x, y, z] = point(t);
            self.land.has([x, y]).then(|| self.draft([x, y])).flatten().map(|ground| z <= ground)
        };
        let (first, last) = (far(HIGHEST as f32 / PART + 1.0), far(LOWEST as f32 / PART - 1.0));
        let step = 0.2;
        let mut t = first;
        while t < last {
            if is_under(t + step) == Some(true) {
                let (mut above, mut under) = (t, t + step);
                for _ in 0..8 {
                    let middle = (above + under) / 2.0;
                    if is_under(middle) == Some(true) { under = middle } else { above = middle }
                }
                return Some(point(under));
            }
            t += step;
        }
        None
    }
    fn brush(&self, reversed: bool, height: i32) -> Brush {
        let hand = &self.brush;
        let (force, part) = (hand.force.clamp(0.02, 1.0), (hand.force.clamp(0.02, 1.0) * 128.0) as i32);
        let does = match hand.kind {
            // four cells a second at the most
            Kind::Raise => Does::Raise((force * 4.0 * f64::from(PARTS) / f64::from(DABS)).round().max(1.0) as i32 * if reversed { -1 } else { 1 }),
            Kind::Level => Does::Level { to: height, by: part.max(4) },
            Kind::Smooth => Does::Smooth(part.max(4)),
            Kind::Rough => Does::Rough { by: (force * 2.5 * f64::from(PARTS) / f64::from(DABS)).round().max(1.0) as i32 * if reversed { -1 } else { 1 }, size: hand.grain.round().max(1.0) as i32, seed: hand.seed },
            Kind::Wear => Does::Wear((force * 256.0) as i32),
            Kind::Terrace => Does::Terrace { step: (hand.tall * f64::from(PARTS)).round() as i32, by: part.max(4) },
            Kind::Crater => Does::Crater((hand.tall * f64::from(PARTS)).round() as i32 * if reversed { -1 } else { 1 }),
            Kind::Step => Does::Step((hand.level * f64::from(PARTS)).round() as i32),
            Kind::Cliff => Does::Cliff(Ledge::new(if reversed { cliffs::EVEN } else { hand.ledge }, hand.is_made)),
            Kind::Pass => Does::Pass(if reversed { Pass::Open } else { Pass::Shut }),
            Kind::Ramp | Kind::Slope | Kind::Ridge | Kind::Restore => Does::Restore,
        };
        Brush { does, radius: Fixed::of(hand.radius).0, soft: if matches!(hand.kind, Kind::Step | Kind::Cliff) { 0 } else { (hand.soft * 256.0) as i32 } }
    }
    fn dab(&mut self, stroke: &mut Stroke, brush: Brush, at: At) {
        // the model asks for the ground while it is changed
        let (land, lining) = (&self.land, &self.lining);
        let below = |x: i32, y: i32| below(land, lining, x, y);
        self.project.dab(stroke, brush, at, &below);
        self.look_at_the_draft();
    }
    fn slope(&mut self, brush: Brush, from: At, to: At) -> bool {
        let (land, lining) = (&self.land, &self.lining);
        let below = |x: i32, y: i32| below(land, lining, x, y);
        let has = self.project.slope(brush, from, to, &below, "Земля: склон");
        self.look_at_the_draft();
        has
    }
    fn ridge(&mut self, brush: Brush, reversed: bool, from: At, to: At) -> bool {
        let by = (self.brush.tall * f64::from(PARTS)).round() as i32 * if reversed { -1 } else { 1 };
        let (land, lining, seed) = (&self.land, &self.lining, self.brush.seed);
        let below = |x: i32, y: i32| below(land, lining, x, y);
        let has = self.project.ridge(brush, by, from, to, seed, &below, if reversed { "Земля: ущелье" } else { "Земля: хребет" });
        self.look_at_the_draft();
        has
    }
    /// The slopes that would be made at a place. What the areas made of the ground counts as well.
    fn ramps_at(&self, place: [f64; 2]) -> Vec<Ramp> {
        let Some(levels) = crate::engine_training::levels_of(&self.project.ground) else { return Vec::new() };
        let level = |x: i32, y: i32| super::lining::level_in(levels.0, &levels.1, x, y);
        self.lining.cast.relief.fit(&level, place, self.brush.wide.round() as i32, self.brush.is_made, self.project.symmetry, self.project.middle)
    }
    /// A click with it, or with Shift. False: nothing came of it.
    fn ramp(&mut self, place: [f64; 2], away: bool) -> bool {
        let has = if away {
            self.project.drop_ramps(place, "Земля: спуск убран")
        } else {
            let all = self.ramps_at(place);
            self.project.add_ramps(&all, "Земля: спуск")
        };
        self.brush.fits_at = None;
        if has {
            self.look_at_the_draft();
            self.touched();
        } else if away && self.lining.cast.cliffs.is_on_a_ramp(place, 0.0) {
            self.say("Этот спуск сделала область: их число в её настройках");
        } else if away {
            self.say("Здесь нет спуска");
        } else {
            self.say("Рядом нет прямого края скалы такой ширины");
        }
        has
    }
    fn stroked(&mut self, stroke: Stroke, kind: Kind) {
        if self.project.stroked(stroke, &format!("Земля: {}", kind.name().to_lowercase())) {
            self.touched();
        }
    }
    /// The stroke in hand has not been.
    pub(super) fn drop_the_stroke(&mut self) {
        if let Some(work) = self.brush.going.take() {
            self.project.unstroked(work.stroke);
            self.look_at_the_draft();
        }
    }

    /// The pointer while the brush is in the hand.
    pub(super) fn brush_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, down, shift, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.primary_down(), input.modifiers.shift, pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let here = if self.brush.is_down() { latest } else { hover };
        self.under.ground = here.and_then(|at| self.meets(&eye, at));
        let at = self.under.at();
        if self.going != Going::Edited || !self.land.is_known() {
            return self.drop_the_stroke();
        }
        if right && hover.is_some() {
            if self.brush.is_down() { self.drop_the_stroke() } else { self.let_go() }
            return;
        }
        if self.brush.kind == Kind::Ramp {
            let place = at.filter(|_| hover.is_some()).map(At::real);
            // the half cells are far enough apart: it is reckoned anew only when the pointer comes to another one
            let key = place.map(|place| (place.map(|k| (k * 2.0).round() as i32), self.brush.wide.round() as i32 * 2 + i32::from(self.brush.is_made)));
            if let (true, Some(place)) = (pressed, place) {
                self.ramp(place, shift);
            } else if key != self.brush.fits_at || shift {
                self.brush.fits = place.filter(|_| !shift).map_or_else(Vec::new, |place| self.ramps_at(place));
                self.brush.fits_at = key.filter(|_| !shift);
            }
            if hover.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            return;
        }
        if let (true, Some(_), Some(from), Some([_, _, z])) = (pressed, hover, at, self.under.ground) {
            self.brush.seed = self.brush.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            self.brush.going = Some(Work { stroke: Stroke::new(self.project.relief()), from, height: (z * PART).round() as i32, last: Instant::now(), dabs: 0 });
            self.tell_of_the_line(from);
        }
        if let Some(mut work) = self.brush.going.take() {
            let kind = self.brush.kind;
            let brush = self.brush(shift, work.height);
            if matches!(kind, Kind::Slope | Kind::Ridge) {
                match at {
                    _ if down => self.brush.going = Some(work),
                    Some(to) => {
                        let has = if kind == Kind::Ridge { self.ridge(brush, shift, work.from, to) } else { self.slope(brush, work.from, to) };
                        if has {
                            self.touched();
                        } else if kind == Kind::Ridge {
                            self.say("Для хребта протяните кисть от одного конца до другого");
                        } else {
                            self.say("Для склона протяните кисть от подножия до верха");
                        }
                    }
                    None => {}
                }
            } else {
                // a press alone is one dab; held, the brush works on at its pace, however many pictures there are
                let due = if work.dabs == 0 { 1 } else if kind == Kind::Crater { 0 } else { (work.last.elapsed().as_secs_f32() * DABS).min(4.0) as u32 };
                if let Some(at) = at.filter(|_| due > 0) {
                    (0..due).for_each(|_| self.dab(&mut work.stroke, brush, at));
                    (work.last, work.dabs) = (Instant::now(), work.dabs + due);
                }
                if down { self.brush.going = Some(work) } else { self.stroked(work.stroke, kind) }
            }
            ui.ctx().request_repaint();
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }
    /// The keys of the brush. False: it is not one of them.
    pub(super) fn brush_key(&mut self, key: egui::Key, shift: bool) -> bool {
        let up = match key {
            egui::Key::OpenBracket => -1.0,
            egui::Key::CloseBracket => 1.0,
            _ => return false,
        };
        let hand = &mut self.brush;
        if hand.kind == Kind::Ramp {
            hand.wide = (hand.wide + up * 2.0).clamp(2.0, f64::from(hots_map_project::ramps::WIDEST));
            return true;
        }
        if shift { hand.force = (hand.force + up * 0.1).clamp(0.1, 1.0) } else { hand.radius = (hand.radius + up * if hand.radius + up * 0.5 < 5.0 { 0.5 } else { 1.0 }).clamp(1.0, 20.0) }
        true
    }

    // ---- on the picture

    /// The draft of what the engine does not have yet, and where the way was shut or opened. `is_free`: the minimap is not there.
    pub(super) fn paint_the_draft(&self, painter: &Painter, eye: &Eye, p: &Palette, is_free: &dyn Fn(Pos2) -> bool) {
        let (cast, was, seen, hand) = (&self.lining.cast, &self.lining.built, self.seen_cast(), self.project.relief());
        let (relief, built) = (&cast.relief, &was.relief);
        let mut cells: Vec<(f32, [Pos2; 4], Color32)> = Vec::new();
        let with_ways = self.tool == Tool::Land;
        let mut squares = cast.differs(was);
        if with_ways {
            squares.extend(relief.differs(&Relief::default()));
        }
        for [left, bottom, right, top] in squares {
            for y in bottom..top {
                for x in left..right {
                    let corners = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]];
                    let off = corners.map(|[x, y]| cast.height(x, y) - seen.height(x, y));
                    let way = relief.pass(x, y);
                    let is_draft = off != [0; 4] || way != built.pass(x, y);
                    if !is_draft && !(with_ways && way != Pass::Own) {
                        continue;
                    }
                    let heights = corners.map(|[x, y]| self.draft_corner(x, y));
                    let [Some(a), Some(b), Some(c), Some(d)] = heights else { continue };
                    let place = |k: usize, z: f32| eye.at([corners[k][0] as f32, corners[k][1] as f32, z + 0.03]);
                    let [Some(i), Some(j), Some(k), Some(l)] = [place(0, a), place(1, b), place(2, c), place(3, d)] else { continue };
                    if ![i, j, k, l].iter().all(|at| is_free(*at)) || ![i, j, k, l].iter().any(|at| painter.clip_rect().expand(80.0).contains(*at)) {
                        continue;
                    }
                    let light = light_on([a, b, c, d]);
                    let mean = off.iter().sum::<i32>() as f32 / 4.0 / PART;
                    // what a road or a river does is seen by its shape: blue would be taken for water
                    let is_a_line = hand.height(x, y) != relief.height(x, y) || hand.pass(x, y) != way;
                    let ground = match way {
                        _ if is_a_line && !with_ways => Color32::from_rgb(128, 116, 100),
                        Pass::Shut => p.danger,
                        Pass::Open => p.success,
                        Pass::Own if mean >= 0.0 => Color32::from_rgb(206, 178, 122),
                        Pass::Own => Color32::from_rgb(112, 152, 196),
                    };
                    let lit = Color32::from_rgb((f32::from(ground.r()) * light) as u8, (f32::from(ground.g()) * light) as u8, (f32::from(ground.b()) * light) as u8);
                    let strength = if off != [0; 4] { 0.82 } else { 0.35 };
                    cells.push((eye.far([x as f32 + 0.5, y as f32 + 0.5, (a + b + c + d) / 4.0]), [i, j, k, l], kit::with_alpha(lit, strength)));
                }
            }
        }
        cells.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut mesh = Mesh::default();
        for (_, corners, color) in cells {
            let first = mesh.vertices.len() as u32;
            corners.iter().for_each(|at| mesh.colored_vertex(*at, color));
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
        painter.add(mesh);
    }
    /// The circles of the brush, on both sides when they are the same, and the way of a slope.
    pub(super) fn brush_marks(&self) -> Vec<(At, f64, bool)> {
        let Some(at) = self.under.at().filter(|_| self.brush.kind != Kind::Ramp) else { return Vec::new() };
        let hand = &self.brush;
        let mut all = vec![at];
        if let (Kind::Slope | Kind::Ridge, Some(work)) = (hand.kind, &hand.going) {
            all.push(work.from);
        }
        let other = |at: &At| Some(self.project.symmetry.place(*at, self.project.middle)).filter(|other| self.project.symmetry != Symmetry::None && other != at);
        let inner = if matches!(hand.kind, Kind::Step | Kind::Cliff | Kind::Pass | Kind::Restore | Kind::Ridge | Kind::Crater) { None } else { Some(hand.radius * (1.0 - hand.soft)).filter(|r| *r > 0.2) };
        let others: Vec<At> = all.iter().filter_map(other).collect();
        let rings = |at: &At, own: bool| std::iter::once((*at, hand.radius, own)).chain(inner.map(|inner| (*at, inner, false))).collect::<Vec<_>>();
        all.iter().flat_map(|at| rings(at, true)).chain(others.iter().map(|at| (*at, hand.radius, false))).collect()
    }
    /// The slopes as they stand, with a click's own: the sides of the way and of the walls beside it, each with its place in the world; how strong.
    pub(super) fn ramp_marks(&self) -> Vec<([[f32; 3]; 2], f32)> {
        if self.brush.kind != Kind::Ramp {
            return Vec::new();
        }
        let height = |[x, y]: [i32; 2], level: u8| {
            // the ground's own height with the hand's hills, without the cliff on it
            let own = self.draft_corner(x, y)? - self.lining.cast.cliffs.lift(x, y) as f32 / PART;
            Some([x as f32, y as f32, own + cliffs::HEIGHTS[usize::from(level.min(3))] as f32 / PART + 0.05])
        };
        let of = |ramp: &Ramp, strength: f32| {
            let (long, half, side) = (ramp.long(), ramp.half, ramp.half + cliffs::WIDE);
            let line = |a: (i32, i32, u8), b: (i32, i32, u8), part: f32| Some(([height(ramp.place(a.0, a.1), a.2)?, height(ramp.place(b.0, b.1), b.2)?], strength * part));
            let (high, low) = (ramp.high, ramp.low);
            // an arrow up the middle of it
            let way = [line((0, -half, high), (long, -half, low), 1.0), line((0, half, high), (long, half, low), 1.0), line((0, -half, high), (0, half, high), 1.0), line((long, -half, low), (long, half, low), 1.0)];
            let walls = [line((0, -side, low), (long, -side, low), 0.45), line((0, side, low), (long, side, low), 0.45), line((long, -side, low), (long, side, low), 0.45)];
            let arrow = [line((long, 0, low), (0, 0, high), 0.8)];
            way.into_iter().chain(walls).chain(arrow).flatten().collect::<Vec<_>>()
        };
        self.lining.cast.cliffs.ramps().iter().flat_map(|ramp| of(ramp, 0.5)).chain(self.brush.fits.iter().enumerate().flat_map(|(k, ramp)| of(ramp, if k == 0 { 1.0 } else { 0.6 }))).collect()
    }
    pub(super) fn slope_from(&self) -> Option<At> {
        self.brush.going.as_ref().filter(|_| matches!(self.brush.kind, Kind::Slope | Kind::Ridge)).map(|work| work.from)
    }
    pub(super) fn brush_hint(&self) -> String {
        let more = Kind::ALL.iter().find(|one| one.0 == self.brush.kind).map_or("", |one| one.4);
        if self.brush.kind == Kind::Ramp { format!("{more}   [ ] — ширина") } else { format!("{more}   [ ] — размер") }
    }

    // ---- the automation

    /// `engine editor land KIND X Y RADIUS [HEIGHT | cells]`, `land slope X Y X Y RADIUS`, `land hand KIND` with the pointer's own ways.
    pub(super) fn land_told(&mut self, rest: &str) -> Result<(), String> {
        let mut words = rest.split_whitespace();
        let word = words.next().unwrap_or("");
        let named = |word: &str| Kind::ALL.iter().find(|one| one.1 == word).map(|one| one.0);
        if word == "hand" {
            self.let_go();
            self.whole.is_open = false;
            (self.tool, self.brush.kind) = (Tool::Land, words.next().and_then(named).ok_or("which?")?);
            return Ok(());
        }
        let is_open = word == "open";
        let kind = if matches!(word, "shut" | "open") { Kind::Pass } else { named(word).ok_or("raise, level, smooth, rough, wear, terrace, ridge, crater, step, slope, shut, open, restore")? };
        let numbers: Vec<f64> = words.filter_map(|word| word.parse().ok()).collect();
        let of = |k: usize| numbers.get(k).copied();
        let place = |k: usize| of(k).zip(of(k + 1)).map(|(x, y)| At::of(x, y)).ok_or("x y");
        if !self.land.is_known() || self.land.corner(place(0)?.real()[0] as i32, place(0)?.real()[1] as i32).is_none() {
            return Err("the ground is not known there".into());
        }
        (self.brush.kind, self.brush.radius) = (kind, of(if matches!(kind, Kind::Slope | Kind::Ridge) { 4 } else { 2 }).unwrap_or(4.0));
        if kind == Kind::Ramp {
            self.brush.wide = of(2).unwrap_or(6.0);
            let has = self.ramp(place(0)?.real(), of(3) == Some(0.0));
            return if has { Ok(()) } else { Err("no cliff for it".into()) };
        }
        if kind == Kind::Slope {
            let has = self.slope(self.brush(false, 0), place(0)?, place(2)?);
            self.touched();
            return if has { Ok(()) } else { Err("no slope".into()) };
        }
        if kind == Kind::Ridge {
            self.brush.tall = of(5).unwrap_or(2.0).abs();
            let has = self.ridge(self.brush(false, 0), of(5).is_some_and(|tall| tall < 0.0), place(0)?, place(2)?);
            self.touched();
            return if has { Ok(()) } else { Err("no ridge".into()) };
        }
        if let (Kind::Terrace | Kind::Crater, Some(tall)) = (kind, of(3)) {
            self.brush.tall = tall;
        }
        let value = (of(3).unwrap_or(8.0) * f64::from(PARTS)).round() as i32;
        let plain = self.brush(is_open, value);
        let does = match kind {
            Kind::Raise => Does::Raise(value),
            Kind::Level => Does::Level { to: value, by: 256 },
            Kind::Step => Does::Step(value),
            Kind::Cliff => Does::Cliff(Ledge::new(value.clamp(0, 3) as u8, self.brush.is_made)),
            _ => plain.does,
        };
        let mut stroke = Stroke::new(self.project.relief());
        // as if it was held for a second
        let times = if matches!(kind, Kind::Rough | Kind::Wear | Kind::Terrace) { DABS as usize } else { 1 };
        for _ in 0..times {
            self.dab(&mut stroke, Brush { does, ..plain }, place(0)?);
        }
        self.stroked(stroke, kind);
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
