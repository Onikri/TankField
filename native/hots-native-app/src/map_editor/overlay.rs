//! What the editor draws over the engine's picture: the grid on the ground, what the things cover, what is in the hand, the row of tools.
use super::land::Eye;
use super::tools::{Drag, Tool, Way};
use super::{Editor, Side};
use crate::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{At, Grid, Id, Symmetry, Thing};
use std::collections::HashSet;

/// Lines nearer to each other than so many points are a haze: only every second, fifth or tenth is drawn then.
const NEAREST: f32 = 9.0;
/// The lines lie a little above the ground.
const ABOVE: f32 = 0.04;

pub(super) const SYMMETRIES: [(Symmetry, &str); 6] = [
    (Symmetry::None, "Без симметрии"), (Symmetry::Turn, "Поворот на 180°"), (Symmetry::LeftRight, "Слева и справа"), (Symmetry::UpDown, "Сверху и снизу"),
    (Symmetry::Rising, "По диагонали ╱"), (Symmetry::Falling, "По диагонали ╲"),
];

pub(super) fn color(p: &Palette, player: u8) -> Color32 {
    match Side::of(player) {
        Side::Blue => p.team_blue,
        Side::Red => p.team_red,
        Side::Nobody => p.gold,
    }
}

struct Sheet<'a> {
    painter: Painter,
    eye: Eye,
    editor: &'a Editor,
    /// The engine's minimap: nothing is drawn over it.
    map: Option<Rect>,
}
impl Sheet<'_> {
    fn at(&self, [x, y]: [f32; 2]) -> Option<Pos2> {
        self.eye.at([x, y, self.editor.draft([x, y])? + ABOVE])
    }
    fn is_free(&self, at: Pos2) -> bool {
        self.map.is_none_or(|map| !map.contains(at))
    }
    fn line(&self, a: [f32; 2], b: [f32; 2], stroke: Stroke) {
        if let (Some(a), Some(b)) = (self.at(a), self.at(b)) {
            if self.is_free(a) && self.is_free(b) {
                self.painter.line_segment([a, b], stroke);
            }
        }
    }
    fn grid(&self, grid: &Grid) {
        let [left, bottom, right, top] = self.editor.land.sides().map(|side| side as f32);
        // how far a cell is on the screen, at the middle of the picture
        let middle = self.editor.land_at_the_middle(&self.eye, self.painter.clip_rect().center());
        let cell = middle.and_then(|[x, y]| Some(self.at([x, y])?.distance(self.at([x + 1.0, y])?))).unwrap_or(0.0);
        let step = grid.step.real() as f32;
        let Some(every) = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0].into_iter().find(|every| cell * step * every >= NEAREST) else { return };
        let off = if grid.middles && every == 1.0 { step / 2.0 } else { 0.0 };
        let step = step * every;
        let line = |from: [f32; 2], way: [f32; 2], length: f32, stroke: Stroke| {
            // the ground bends: a point for every two cells
            let count = (length / 2.0).ceil().max(1.0) as usize;
            let mut before: Option<Pos2> = None;
            for k in 0..=count {
                let far = length * k as f32 / count as f32;
                let now = self.at([from[0] + way[0] * far, from[1] + way[1] * far]).filter(|at| self.is_free(*at));
                if let (Some(a), Some(b)) = (before, now) {
                    if self.painter.clip_rect().intersects(Rect::from_two_pos(a, b)) {
                        self.painter.line_segment([a, b], stroke);
                    }
                }
                before = now;
            }
        };
        let of = |k: i32| Stroke::new(1.0, Color32::from_white_alpha(if k.rem_euclid(5) == 0 { 60 } else { 26 }));
        let lines = |low: f32, high: f32| {
            let first = ((low - off) / step).ceil() as i32;
            let last = ((high - off) / step).floor() as i32;
            (first..=last).map(move |k| (k, k as f32 * step + off))
        };
        lines(left, right).for_each(|(k, x)| line([x, bottom], [0.0, 1.0], top - bottom, of(k)));
        lines(bottom, top).for_each(|(k, y)| line([left, y], [1.0, 0.0], right - left, of(k)));
        let side = Stroke::new(1.5, Color32::from_white_alpha(120));
        line([left, bottom], [0.0, 1.0], top - bottom, side);
        line([right, bottom], [0.0, 1.0], top - bottom, side);
        line([left, bottom], [1.0, 0.0], right - left, side);
        line([left, top], [1.0, 0.0], right - left, side);
    }
    fn ring(&self, at: At, reach: f64, stroke: Stroke) {
        let [x, y] = at.real();
        let corner = |k: usize| {
            let (sin, cos) = (k as f64 / 48.0 * std::f64::consts::TAU).sin_cos();
            [(x + reach * cos) as f32, (y + reach * sin) as f32]
        };
        (0..48).for_each(|k| self.line(corner(k), corner(k + 1), stroke));
    }
    /// The circle to stand in, the guards at their posts, the banner, and how far the guards go after a hero.
    fn camp(&self, thing: &Thing, leash: Option<f64>, color: Color32, width: f32, fill: u8) {
        let hots_map_project::What::Camp(camp) = &thing.what else { return };
        self.ring(thing.at, camp.radius.real(), Stroke::new(width, color));
        if let Some(leash) = leash {
            self.ring(thing.at, leash, Stroke::new(1.0, kit::with_alpha(color, 0.45)));
        }
        for guard in camp.posts(thing.at, thing.facing) {
            self.thing(&Thing::unit(&guard.unit, 0, guard.at, guard.facing), color, width, fill);
        }
        let flag = camp.flag(thing.at, thing.facing);
        self.ring(flag, 0.35, Stroke::new(width, color));
        if let Some(at) = self.at(flag.real().map(|x| x as f32)).filter(|at| self.is_free(*at)) {
            self.painter.text(at, Align2::CENTER_CENTER, icons::FLAG_BANNER, FontId::proportional(14.0), color);
        }
    }
    /// What the thing covers and where it looks.
    fn thing(&self, thing: &Thing, color: Color32, width: f32, fill: u8) {
        let Some(book) = &self.editor.book else { return };
        let name = thing.what.name();
        let [x, y] = book.kinds.seat(name, thing.at).real().map(|x| x as f32);
        let stroke = Stroke::new(width, color);
        if let hots_map_project::What::Camp(camp) = &thing.what {
            return self.camp(thing, Some(camp.leash.real()), color, width, fill);
        }
        if let hots_map_project::What::Decor(decor) = &thing.what {
            if let Some(entry) = self.editor.browser.library.as_ref().and_then(|library| library.entry(name)) {
                if let Some(model) = entry.variants.iter().find(|model| model.number == decor.variation) {
                    if let Some([lo, hi]) = model.bounds {
                        let angle = thing.facing.turned(hots_map_project::Angle::of(90.0));
                        let point = |a:f32,b:f32| {
                            let scale=decor.scale.real();
                            let offset=At::of(f64::from(a*entry.scale[0])*scale,f64::from(b*entry.scale[1])*scale);
                            thing.at.plus(offset.around(At::default(),angle)).real().map(|n|n as f32)
                        };
                        let corners = [point(lo[0],lo[1]),point(hi[0],lo[1]),point(hi[0],hi[1]),point(lo[0],hi[1])];
                        for i in 0..4 {
                            self.line(corners[i],corners[(i+1)%4],stroke);
                        }
                        if let Some(ends) = model.ends {
                            let pose = hots_map_project::joints::Pose::new(thing.at, thing.facing, decor.scale.real());
                            for end in ends.0 {
                                let xy = pose.world(end).at.real().map(|n|n as f32);
                                if let Some(at) = self.at(xy).filter(|at| self.is_free(*at)) {
                                    self.painter.circle_filled(at, 3.5, color);
                                }
                            }
                        }
                        return;
                    }
                }
            }
        }
        // the three cells of a belt and where it carries
        if let Some(way) = hots_map_project::role::belt(name) {
            let (sin, cos) = way.to_radians().sin_cos();
            let [px, py] = thing.at.real();
            let at = |along: f64, aside: f64| [(px + along * cos - aside * sin) as f32, (py + along * sin + aside * cos) as f32];
            let corners = [[-1.5, -1.5], [1.5, -1.5], [1.5, 1.5], [-1.5, 1.5]].map(|[i, j]: [f64; 2]| [(px + i) as f32, (py + j) as f32]);
            (0..4).for_each(|k| self.line(corners[k], corners[(k + 1) % 4], stroke));
            for from in [-0.95, -0.15, 0.65] {
                self.line(at(from - 0.35, -0.7), at(from + 0.35, 0.0), Stroke::new(width + 0.8, color));
                self.line(at(from + 0.35, 0.0), at(from - 0.35, 0.7), Stroke::new(width + 0.8, color));
            }
            return;
        }
        let ground = book.kinds.get(name).map_or(&[][..], |kind| &kind.ground);
        let mut reach = book.radius(name).unwrap_or(0.5).clamp(0.4, 6.0);
        if ground.is_empty() {
            let corner = |k: usize| {
                let (sin, cos) = (k as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                [x + reach * cos, y + reach * sin]
            };
            if fill > 0 {
                let round: Option<Vec<Pos2>> = (0..24).map(|k| self.at(corner(k)).filter(|at| self.is_free(*at))).collect();
                if let Some(round) = round {
                    self.painter.add(Shape::convex_polygon(round, kit::with_alpha(color, f32::from(fill) / 255.0), Stroke::NONE));
                }
            }
            (0..24).for_each(|k| self.line(corner(k), corner(k + 1), stroke));
        } else {
            let cells: HashSet<[i32; 2]> = ground.iter().copied().collect();
            reach = ground.iter().flatten().map(|side| side.abs()).max().unwrap_or(1) as f32 / 2.0 + 0.5;
            for [i, j] in &cells {
                let (a, b) = (x + *i as f32 / 2.0, y + *j as f32 / 2.0);
                let corners = [[a - 0.5, b - 0.5], [a + 0.5, b - 0.5], [a + 0.5, b + 0.5], [a - 0.5, b + 0.5]];
                if fill > 0 {
                    let square: Option<Vec<Pos2>> = corners.iter().map(|at| self.at(*at).filter(|at| self.is_free(*at))).collect();
                    if let Some(square) = square {
                        self.painter.add(Shape::convex_polygon(square, kit::with_alpha(color, f32::from(fill) / 255.0), Stroke::NONE));
                    }
                }
                for (k, beside) in [[0, -2], [2, 0], [0, 2], [-2, 0]].into_iter().enumerate() {
                    if !cells.contains(&[i + beside[0], j + beside[1]]) {
                        self.line(corners[k], corners[(k + 1) % 4], stroke);
                    }
                }
            }
        }
        if self.editor.is_unseen(name) {
            return;
        }
        let (sin, cos) = (thing.facing.degrees() as f32).to_radians().sin_cos();
        let (near, far) = (reach, reach + 1.0);
        let tip = [x + far * cos, y + far * sin];
        self.line([x + near * cos, y + near * sin], tip, stroke);
        for side in [0.35, -0.35] {
            self.line(tip, [tip[0] - 0.4 * cos - side * sin, tip[1] - 0.4 * sin + side * cos], stroke);
        }
    }
}

impl Editor {
    /// The place of the ground at a point of the screen, as good as a flat ground gives it.
    fn land_at_the_middle(&self, eye: &Eye, at: Pos2) -> Option<[f32; 2]> {
        let [left, bottom, right, top] = self.land.sides().map(|side| side as f32);
        let mut best: Option<(f32, [f32; 2])> = None;
        for i in 0..=8 {
            for j in 0..=8 {
                let place = [left + (right - left) * i as f32 / 8.0, bottom + (top - bottom) * j as f32 / 8.0];
                let Some(there) = self.land.height(place).and_then(|z| eye.at([place[0], place[1], z])) else { continue };
                let far = there.distance(at);
                if best.is_none_or(|best| far < best.0) {
                    best = Some((far, place));
                }
            }
        }
        best.map(|best| best.1)
    }
    /// Why it cannot stand there; the things in the hand or dragged are not in each other's way.
    fn hindered(&self, thing: &Thing, taken: &HashSet<[i32; 2]>) -> bool {
        let Some(book) = &self.book else { return false };
        let at = book.kinds.seat(thing.what.name(), thing.at);
        let real = at.real().map(|x| x as f32);
        !self.land.has(real) || self.cells(thing).iter().any(|cell| taken.contains(cell))
    }
    /// The cells of the map a thing covers.
    pub(super) fn cells(&self, thing: &Thing) -> Vec<[i32; 2]> {
        let Some(book) = &self.book else { return Vec::new() };
        let [x, y] = book.kinds.seat(thing.what.name(), thing.at).real();
        let ground = book.kinds.get(thing.what.name()).map_or(&[][..], |kind| &kind.ground);
        ground.iter().map(|[i, j]| [(x + f64::from(*i) / 2.0).floor() as i32, (y + f64::from(*j) / 2.0).floor() as i32]).collect()
    }
    fn taken(&self, without: &[Id]) -> HashSet<[i32; 2]> {
        self.project.things().filter(|(id, _)| !without.contains(id)).flat_map(|(_, thing)| self.cells(thing)).collect()
    }
    /// Those whose place is in the frame drawn on the screen.
    pub(super) fn choose_in_frame(&mut self, drag: &Drag, engine: &Engine, whole: Rect) {
        let Way::Frame { to, adds } = drag.what else { return };
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let frame = Rect::from_two_pos(drag.begun, to);
        let is_in = |thing: &Thing| {
            let at = thing.at.real().map(|x| x as f32);
            self.land.height(at).and_then(|z| eye.at([at[0], at[1], z])).is_some_and(|at| frame.contains(at))
        };
        let found: Vec<Id> = self.project.things().filter(|(id, thing)| is_in(thing) && !self.is_out_of_reach(*id, thing)).map(|(id, _)| id).collect();
        if !adds {
            self.chosen.clear();
        }
        for id in found {
            if !self.chosen.contains(&id) {
                self.chosen.push(id);
            }
        }
    }

    pub(super) fn paint(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, size: Vec2) {
        if self.browser.open {
            self.catalog(ui,response.rect.intersect(whole));
            return;
        }
        self.drop_card(ui,response,engine,whole,size);
        let p = kit::pal(ui);
        let map = engine.shared.talk.layout().map.filter(|map| map.apart.is_none()).map(|map| {
            let [left, top, right, bottom] = map.place;
            let at = |x: f32, y: f32| whole.min + Vec2::new(x, y) / size * whole.size();
            Rect::from_min_max(at(left, top), at(right, bottom)).expand(4.0)
        });
        let free = ui.input(|input| input.modifiers.alt);
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        self.off = self.under.ground.and_then(|at| eye.at(at)).zip(ui.input(|input| input.pointer.latest_pos())).map(|(at, pointer)| at.distance(pointer));
        self.go_on_with_the_paint(ui.ctx());
        self.go_on_with_the_whole(ui.ctx());
        let sheet = Sheet { painter: ui.painter().with_clip_rect(response.rect.intersect(whole)), eye, editor: self, map };
        if self.is_off || self.tool == Tool::Land {
            self.paint_the_draft(&sheet.painter, &sheet.eye, &p, &|at| sheet.is_free(at));
        }
        if self.is_off {
            self.paint_the_drawing(&sheet.painter, &sheet.eye, &|at| sheet.is_free(at));
            self.paint_the_water(&sheet.painter, &sheet.eye, &|at| sheet.is_free(at));
            engine.paint_again(&sheet.painter, response.rect, self.things_on_the_screen(&sheet.eye, sheet.painter.clip_rect()));
        }
        self.paint_the_backdrop(&sheet.painter, &sheet.eye, &|at| sheet.is_free(at));
        self.paint_the_check(&sheet.painter, &sheet.eye, &p, &|at| sheet.is_free(at));
        if self.project.grid.on {
            sheet.grid(&self.project.grid);
        }
        if self.tool == Tool::Land && !self.whole.is_open {
            for (at, radius, own) in self.brush_marks() {
                sheet.ring(at, radius, if own { Stroke::new(2.0, p.accent) } else { Stroke::new(1.0, kit::with_alpha(p.accent, 0.6)) });
            }
            for ([a, b], strength) in self.ramp_marks() {
                if let (Some(from), Some(to)) = (sheet.eye.at(a), sheet.eye.at(b)) {
                    if sheet.is_free(from) && sheet.is_free(to) {
                        sheet.painter.line_segment([from, to], Stroke::new(2.0, kit::with_alpha(p.accent, strength)));
                    }
                }
            }
            if let (Some(from), Some(to)) = (self.slope_from(), self.under.at()) {
                sheet.line(from.real().map(|x| x as f32), to.real().map(|x| x as f32), Stroke::new(2.0, p.accent));
            }
        }
        if self.tool == Tool::Paint {
            let (rings, lines) = self.pencil_marks();
            for (at, radius, own) in rings {
                sheet.ring(at, radius, if own { Stroke::new(2.0, p.accent) } else { Stroke::new(1.0, kit::with_alpha(p.accent, 0.6)) });
            }
            lines.into_iter().for_each(|(from, to)| sheet.line(from, to, Stroke::new(2.0, p.accent)));
        }
        if self.tool == Tool::Line {
            let (ways, points) = self.line_marks();
            for (way, strength) in ways {
                way.windows(2).for_each(|pair| sheet.line(pair[0], pair[1], Stroke::new(if strength < 1.0 { 1.0 } else { 2.0 }, kit::with_alpha(p.accent, strength))));
            }
            for (place, own) in points {
                if let Some(at) = sheet.at(place).filter(|at| sheet.is_free(*at)) {
                    sheet.painter.circle(at, if own { 6.0 } else { 4.0 }, if own { Color32::WHITE } else { kit::with_alpha(Color32::WHITE, 0.5) }, Stroke::new(2.0, p.accent));
                }
            }
        }
        if self.tool == Tool::Strew {
            for (at, radius, own) in self.strew_marks() {
                sheet.ring(at, radius, if own { Stroke::new(2.0, p.accent) } else { Stroke::new(1.0, kit::with_alpha(p.accent, 0.6)) });
            }
        }
        if self.tool == Tool::Area {
            self.show_the_areas(&|a, b, width, strength| sheet.line(a, b, Stroke::new(width, kit::with_alpha(p.accent, strength))), &|at, radius, color| {
                if let Some(at) = sheet.at(at).filter(|at| sheet.is_free(*at)) {
                    sheet.painter.circle(at, radius, color, Stroke::new(2.0, p.accent));
                }
            });
        }
        if self.tool == Tool::Mark {
            for mark in self.all_marks() {
                let color = match mark.is_blue { Some(true) => p.team_blue, Some(false) => p.team_red, None => p.gold };
                sheet.ring(mark.at, mark.radius, Stroke::new(if mark.is_held { 3.0 } else { 2.0 }, color));
                if let Some(at) = sheet.at(mark.at.real().map(|x| x as f32)).filter(|at| sheet.is_free(*at)) {
                    sheet.painter.circle(at, 15.0, Color32::from_black_alpha(190), Stroke::new(2.0, color));
                    sheet.painter.text(at, Align2::CENTER_CENTER, mark.icon, FontId::proportional(16.0), Color32::WHITE);
                    sheet.painter.text(at + Vec2::new(0.0, 25.0), Align2::CENTER_CENTER, mark.label, FontId::proportional(12.0), Color32::WHITE);
                }
            }
            if let Some([a, b]) = self.project.bounds.map(|corners| corners.map(|at| at.real().map(|x| x as f32))) {
                let corners = [a, [b[0], a[1]], b, [a[0], b[1]]];
                (0..4).for_each(|k| sheet.line(corners[k], corners[(k + 1) % 4], Stroke::new(2.0, p.gold)));
            }
            for lane in self.project.lanes() {
                for pair in lane.windows(2) {
                    let [a, b] = [pair[0], pair[1]].map(|at| at.real().map(|x| x as f32));
                    sheet.line(a, b, Stroke::new(2.0, p.gold));
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    for side in [0.18, -0.18] {
                        sheet.line(b, [b[0] - dx * 0.2 - dy * side, b[1] - dy * 0.2 + dx * side], Stroke::new(2.0, p.gold));
                    }
                }
            }
        }
        self.paint_the_piece(&p, &|a, b, stroke| sheet.line(a, b, stroke), &|at, radius, stroke| sheet.ring(at, radius, stroke));
        self.paint_the_ruler(&sheet.painter, &p, &|a, b, stroke| sheet.line(a, b, stroke), &|at, radius, stroke| sheet.ring(at, radius, stroke), &|at| sheet.at(at).filter(|at| sheet.is_free(*at)), &|at| sheet.is_free(at));
        // where the map's rules look
        for (at, radius, own, number) in self.circles() {
            let colour = Self::ring_colour(&p, own);
            sheet.ring(at, radius, Stroke::new(if own { 3.0 } else { 2.0 }, colour));
            if let Some(at) = sheet.at(at.real().map(|x| x as f32)).filter(|at| sheet.is_free(*at)) {
                sheet.painter.circle(at, 12.0, Color32::from_black_alpha(200), Stroke::new(2.0, colour));
                sheet.painter.text(at, Align2::CENTER_CENTER, number, FontId::proportional(13.0), Color32::WHITE);
            }
        }
        // where the units go when the map is played
        for (places, own, is_round) in self.routes() {
            let real = |at: At| at.real().map(|x| x as f32);
            let color = kit::with_alpha(p.gold, if own { 1.0 } else { 0.45 });
            let ends = is_round.then(|| [places[places.len() - 1], places[0]]);
            for pair in places.windows(2).chain(ends.iter().map(|ends| &ends[..])) {
                let (a, b) = (real(pair[0]), real(pair[1]));
                sheet.line(a, b, Stroke::new(if own { 2.5 } else { 1.0 }, color));
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let far = dx.hypot(dy).max(0.01);
                let (dx, dy) = (dx / far, dy / far);
                for side in [0.5, -0.5] {
                    sheet.line(b, [b[0] - dx - dy * side, b[1] - dy + dx * side], Stroke::new(if own { 2.5 } else { 1.0 }, color));
                }
            }
            for (k, place) in places.iter().enumerate().skip(1).filter(|_| own) {
                if let Some(at) = sheet.at(real(*place)).filter(|at| sheet.is_free(*at)) {
                    sheet.painter.circle(at, 10.0, Color32::from_black_alpha(200), Stroke::new(2.0, color));
                    sheet.painter.text(at, Align2::CENTER_CENTER, k, FontId::proportional(12.0), Color32::WHITE);
                }
            }
            if let (true, Some(to)) = (own && self.is_pathing(), self.under.at()) {
                sheet.line(real(places[places.len() - 1]), real(to), Stroke::new(1.5, kit::with_alpha(p.gold, 0.6)));
            }
        }
        for id in &self.failed {
            if let Some(thing) = self.project.get(*id) {
                sheet.thing(thing, p.danger, 2.0, 60);
            }
        }
        // the leash of a camp that is not chosen would only be in the way
        for (_, thing) in self.project.things().filter(|(id, thing)| thing.is_camp() && !self.chosen.contains(id)) {
            sheet.camp(thing, None, kit::with_alpha(Color32::WHITE, 0.45), 1.0, 0);
        }
        // how far a point reaches is seen by nothing else
        for (_, thing) in self.project.things().filter(|(id, _)| !self.chosen.contains(id)) {
            if let Some(hots_map_project::Role::Point { radius, .. } | hots_map_project::Role::Altar { radius, .. }) = &thing.role {
                sheet.ring(thing.at, radius.real(), Stroke::new(1.0, kit::with_alpha(Color32::WHITE, 0.5)));
            }
        }
        // what bars the way has no picture of its own
        for (_, thing) in self.project.things().filter(|(id, thing)| self.is_unseen(thing.what.name()) && !self.chosen.contains(id)) {
            sheet.thing(thing, kit::with_alpha(p.warning, 0.6), 1.0, 40);
        }
        let dragged = self.dragged();
        let hovered = self.under.at().filter(|_| matches!(self.tool, Tool::Choose | Tool::Move | Tool::Turn) && self.drag.is_none()).and_then(|at| self.thing_at(at, &[]));
        if let Some(thing) = hovered.filter(|id| !self.chosen.contains(id)).and_then(|id| self.project.get(id)) {
            sheet.thing(thing, kit::with_alpha(color(&p, thing.player), 0.8), 1.5, 0);
        }
        for thing in self.chosen.iter().filter_map(|id| self.project.get(*id)) {
            let faint = !dragged.is_empty();
            sheet.thing(thing, kit::with_alpha(Color32::WHITE, if faint { 0.35 } else { 0.95 }), if faint { 1.0 } else { 2.0 }, if faint { 0 } else { 28 });
            if let Some(pair) = thing.pair.filter(|pair| !self.chosen.contains(&pair.with)).and_then(|pair| self.project.get(pair.with)) {
                sheet.thing(pair, kit::with_alpha(color(&p, pair.player), 0.7), 1.0, 0);
            }
        }
        if let Some(gizmo) = self.gizmo() {
            use super::gizmo::{Part, COLORS};
            let real = |at: At| at.real().map(|x| x as f32);
            sheet.ring(gizmo.middle, gizmo.reach, Stroke::new(1.5, kit::with_alpha(COLORS[2], 0.7)));
            for k in 0..2 {
                sheet.line(real(gizmo.middle), real(gizmo.place(Part::Along(k))), Stroke::new(3.0, COLORS[k]));
            }
            for guard in &gizmo.guards {
                let [stands, looks] = super::crew::handles(guard, gizmo.middle);
                sheet.line(real(stands), real(looks), Stroke::new(2.0, COLORS[2]));
            }
            let pointer = ui.input(|input| input.pointer.latest_pos());
            for part in gizmo.parts() {
                let Some(at) = sheet.at(real(gizmo.place(part))).filter(|at| sheet.is_free(*at)) else { continue };
                let (color, icon) = match part {
                    Part::Along(k) => (COLORS[k], if k == 0 { icons::ARROW_RIGHT } else { icons::ARROW_UP }),
                    Part::Turn => (COLORS[2], icons::ARROWS_CLOCKWISE),
                    Part::Size => (COLORS[3], icons::ARROWS_OUT),
                    Part::Guard(_) => (COLORS[3], icons::HAND_GRABBING),
                    Part::Look(_) => (COLORS[2], icons::EYE),
                };
                let is_near = pointer.is_some_and(|pointer| pointer.distance(at) < 13.0);
                sheet.painter.circle(at, if is_near { 14.0 } else { 11.0 }, if is_near { color } else { Color32::from_black_alpha(200) }, Stroke::new(2.0, color));
                sheet.painter.text(at, Align2::CENTER_CENTER, icon, FontId::proportional(13.0), if is_near { Color32::BLACK } else { Color32::WHITE });
            }
        }
        // what is to be put, or stands elsewhere when the button goes up
        let (new, without, lines) = match (&self.drag, self.tool, self.under.at()) {
            (Some(drag), ..) => {
                let pairs = self.chosen.iter().filter_map(|id| Some(self.project.get(*id)?.pair?.with));
                (dragged, self.chosen.iter().copied().chain(pairs).collect(), if let Way::Move { lines, .. } = drag.what { lines } else { [None; 2] })
            }
            (None, Tool::Put, Some(at)) => {
                let (things, lines) = self.in_hand(at, free);
                (things, Vec::new(), lines)
            }
            _ => (Vec::new(), Vec::new(), [None; 2]),
        };
        if let (Some(first), Some(book)) = (new.first(), &self.book) {
            let taken = self.taken(&without);
            for thing in &new {
                let other = if self.drag.as_ref().is_none_or(|drag| matches!(drag.what, Way::Line { .. })) { self.project.other(&book.kinds, thing) } else { None };
                sheet.thing(thing, if self.hindered(thing, &taken) { p.danger } else { p.success }, 2.0, 46);
                if let Some(other) = other {
                    sheet.thing(&other, kit::with_alpha(if self.hindered(&other, &taken) { p.danger } else { color(&p, other.player) }, 0.8), 1.5, 24);
                }
            }
            let to = first.at.real().map(|x| x as f32);
            for line in lines.into_iter().flatten() {
                sheet.line(line.real().map(|x| x as f32), to, Stroke::new(1.0, p.accent));
            }
        }
        if let Some(Drag { what: Way::Frame { to, .. }, begun, moves: true, .. }) = &self.drag {
            sheet.painter.rect(Rect::from_two_pos(*begun, *to), 2.0, kit::with_alpha(p.accent, 0.12), Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
        }
        if let Some(at) = ui.input(|input| input.pointer.latest_pos()).filter(|_| self.drag.as_ref().is_some_and(|drag| drag.moves)) {
            let text = match self.drag.as_ref().map(|drag| drag.what) {
                Some(Way::Move { by, .. }) => Some(format!("{} : {}", signed(by.real()[0]), signed(by.real()[1]))),
                Some(Way::Turn { by, .. }) => Some(format!("{}°", signed((by.degrees() + 180.0).rem_euclid(360.0) - 180.0))),
                Some(Way::Size { by, .. }) => Some(format!("×{}", number(by))),
                Some(Way::Line { .. }) => Some(format!("{} шт.", new.len())),
                _ => None,
            };
            if let Some(text) = text {
                let galley = sheet.painter.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);
                let place = Align2::LEFT_BOTTOM.anchor_size(at + Vec2::new(16.0, -10.0), galley.size());
                sheet.painter.rect_filled(place.expand2(Vec2::new(7.0, 4.0)), 5.0, Color32::from_black_alpha(190));
                sheet.painter.galley(place.min, galley, Color32::WHITE);
            }
        }
        self.tools(ui, response.rect.intersect(whole));
    }
}

/// A text at the left side of a place this wide, cut when it is longer.
pub(super) fn left(ui: &mut egui::Ui, width: f32, text: egui::RichText) {
    ui.allocate_ui_with_layout(Vec2::new(width, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(text).truncate());
    });
}
/// Without zeros nobody needs, with the comma.
pub(super) fn number(x: f64) -> String {
    let text = format!("{x:.2}");
    text.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}
fn signed(x: f64) -> String {
    format!("{}{}", if x > 0.0 { "+" } else { "" }, number(x))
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
