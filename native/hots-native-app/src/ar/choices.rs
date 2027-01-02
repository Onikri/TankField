//! The decision of a moment (engine_lessons/choice.rs) as it is seen: what one can do lies on the ground in front of the hero, what is chosen
//! is played beside the shadow of how it was, and in the end the ways of all choices lie there side by side with what became of the hero on
//! each. The card beside it tells how it stands and takes the answer.
use super::figure::{far, rgba, told, Units, COLORS};
use super::{ring_at, Layer, View};
use crate::egui::{self, Align, Align2, Color32, FontId, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::engine_lessons::choice::{self, Choices, Moment, Phase, Sign, Stand, Why};
use crate::engine_ui;
use crate::engine_view::Engine;
use crate::theme::{self, Palette};
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::ar::{Form, Pattern, Place, Shape};

const WIDTH: f32 = 330.0;
/// Of the choices, by their numbers: neither side's own.
const OF: [Color32; 5] = [COLORS[2].0, COLORS[6].0, COLORS[5].0, COLORS[4].0, Color32::from_rgb(255, 146, 60)];
const WAS: Color32 = Color32::from_rgb(214, 226, 244);

fn color(k: usize) -> Color32 {
    OF[k % OF.len()]
}

pub fn in_the_picture(ui: &egui::Ui, engine: &mut Engine, view: &View, units: &Units, layer: &mut Layer) {
    if !engine.lessons.choice.is_on() {
        return;
    }
    let Some(moment) = engine.lessons.choice.moment else { return };
    let hero = engine_ui::hero_of_player(engine, moment.player).filter(|tag| units.contains_key(tag));
    let at = hero.and_then(|tag| units.get(&tag).copied());
    let is_moved = engine.look_at.is_some() || engine.focus.is_some() || ui.input(|input| input.pointer.middle_down());
    let part = 1.0 - (-ui.input(|input| input.stable_dt).min(0.1) * 1.6).exp();
    if let Some(to) = choice::camera(engine, at, part, is_moved) {
        engine.look_at = Some(to);
    }
    let gone = choice::gone(engine);
    let choices = &engine.lessons.choice;
    let time = ui.input(|input| input.time) as f32;
    // the hero it is about
    if let Some(tag) = hero {
        let beat = 0.1 * (time * 4.0).sin();
        layer.shapes.push(Shape::new(ring_at(Place::unit(tag, 0.0), 1.35 + beat), rgba(Color32::WHITE)).dashes(0.6, 0.35, 1.0).width(0.11).glow(1.3));
    }
    match choices.phase {
        Phase::Open { .. } | Phase::Counts | Phase::Counted => {
            let from = at.unwrap_or(moment.place);
            // how far the weapons of those reach who are near
            if let Some(known) = &engine.ar.fight.known {
                for player in &choices.stand.near[1] {
                    let person = known.holo.people.iter().find(|one| one.place == *player).filter(|one| one.weapon > 0.0);
                    let (Some(person), Some(tag)) = (person, engine_ui::hero_of_player(engine, *player)) else { continue };
                    layer.shapes.push(Shape::new(ring_at(Place::unit(tag, 0.0), person.body + person.weapon), rgba(COLORS[1].0)).fill(0.07, Pattern::None).dashes(0.5, 0.5, 0.0).width(0.05).glow(0.4));
                }
            }
            layer.rank = 1;
            for (k, one) in choices.all.iter().enumerate().filter(|(k, _)| !choices.is_refused(*k)) {
                let shown = if choices.answer.or(choices.hovered).is_none_or(|chosen| chosen == k) { 1.0 } else { 0.35 };
                sign(&one.sign, k, &format!("{} · {}", k + 1, one.label), hero, from, units, shown, view, layer);
            }
        }
        Phase::Plays => {
            let k = choices.shown;
            // what one has chosen, in the first seconds of it
            if let (Some(one), true) = (choices.all.get(k), gone < 0.3) {
                layer.rank = 1;
                sign(&one.sign, k, &one.label, hero, at.unwrap_or(moment.place), units, ((0.3 - gone) / 0.1).clamp(0.0, 1.0), view, layer);
            }
            if let Some(outcome) = choices.outcomes.get(k) {
                let count = ((outcome.way.len() as f32 * gone) as usize).min(outcome.way.len());
                way(&outcome.way[..count], color(k), 0.14, 0.9, layer);
            }
            shadow(engine, moment, view, layer);
        }
        Phase::Shown => {
            let ranked = choices.ranked();
            for (place, k) in ranked.iter().enumerate() {
                let (outcome, one) = (&choices.outcomes[*k], &choices.all[*k]);
                let lit = choices.hovered.map_or(*k == choices.shown || place == 0, |hovered| hovered == *k);
                let color = color(*k);
                way(&outcome.way, color, if lit { 0.2 } else { 0.1 }, if lit { 1.0 } else { 0.5 }, layer);
                let Some(end) = outcome.way.last() else { continue };
                if outcome.fell {
                    layer.shapes.push(Shape::new(Form::Cross { at: Place::ground(*end), radius: 0.8 }, rgba(color)).width(0.18).glow(1.0));
                } else {
                    layer.shapes.push(Shape::new(ring_at(Place::ground(*end), 0.75), rgba(color)).fill(0.35, Pattern::None).width(0.1));
                }
                layer.rank = if lit { 1 } else { 3 };
                let off = view.nearer(1.1);
                layer.word(Place::ground([end[0] + off[0], end[1] + off[1]]), &format!("{} · {}\n{}", k + 1, one.label, became(outcome)), color, if lit { 13.0 } else { 11.5 }, true, if lit { 1.0 } else { 0.8 });
            }
            shadow(engine, moment, view, layer);
        }
        _ => {}
    }
}
fn way(points: &[[f32; 2]], color: Color32, width: f32, shown: f32, layer: &mut Layer) {
    // one place a second or so is enough, and none on the same spot
    let mut all: Vec<[f32; 2]> = Vec::new();
    for at in points {
        if all.last().is_none_or(|last| far(*last, *at) > 0.6) {
            all.push(*at);
        }
    }
    if all.len() > 1 {
        layer.shapes.push(Shape::new(Form::Way { points: all.into_iter().map(Place::ground).collect(), head: 0.0 }, rgba(color)).width(width).glow(1.0).shown(shown));
    }
}
/// How the hero went in the match, up to the same loop.
fn shadow(engine: &Engine, moment: Moment, view: &View, layer: &mut Layer) {
    let (Some(known), Some(now)) = (&engine.ar.fight.known, engine.position()) else { return };
    let (holo, every) = (&known.holo, known.holo.every.max(1));
    let k = |at: u32| (at.saturating_sub(holo.first) / every) as usize;
    let Some(all) = holo.ways.get(usize::from(moment.player) - 1) else { return };
    let until = k(now as u32).min(all.len().saturating_sub(1));
    let went: Vec<[f32; 2]> = all.get(k(moment.at)..=until).into_iter().flatten().take_while(|at| at[0] >= 0).map(|at| at.map(|v| f32::from(v) / 10.0)).collect();
    let is_dead = went.len() < until + 1 - k(moment.at).min(until);
    let Some(last) = went.last().copied() else { return };
    let mut points: Vec<[f32; 2]> = Vec::new();
    for at in &went {
        if points.last().is_none_or(|last| far(*last, *at) > 0.6) {
            points.push(*at);
        }
    }
    if points.len() > 1 {
        layer.shapes.push(Shape::new(Form::Way { points: points.into_iter().map(Place::ground).collect(), head: 0.0 }, rgba(WAS)).dashes(0.35, 0.3, 0.0).width(0.09).shown(0.7));
    }
    layer.rank = 2;
    let off = view.nearer(1.0);
    if is_dead {
        layer.shapes.push(Shape::new(Form::Cross { at: Place::ground(last), radius: 0.7 }, rgba(WAS)).width(0.14).shown(0.8));
    } else {
        layer.shapes.push(Shape::new(ring_at(Place::ground(last), 0.75), rgba(WAS)).fill(0.2, Pattern::Hatch).width(0.07).shown(0.8));
    }
    layer.word(Place::ground([last[0] + off[0], last[1] + off[1]]), if is_dead { "В матче: погиб здесь" } else { "В матче" }, WAS, 11.5, true, 0.85);
}
#[allow(clippy::too_many_arguments)]
fn sign(sign: &Sign, k: usize, word: &str, hero: Option<u32>, from: [f32; 2], units: &Units, shown: f32, view: &View, layer: &mut Layer) {
    let color = color(k);
    let me = hero.map_or(Place::ground(from), |tag| Place::unit(tag, 0.0));
    let along = |to: [f32; 2], part: f32| [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part];
    // a far goal is out of the picture: the arrow shows the way there
    let near = |to: [f32; 2]| along(to, (11.0 / far(from, to).max(0.1)).min(1.0));
    let arrow = |points: Vec<Place>| Shape::new(Form::Way { points, head: 1.3 }, rgba(color)).dashes(0.9, 0.35, 3.0).width(0.2).glow(1.3).shown(shown);
    let place = match sign {
        Sign::Go(to) => {
            let end = near(*to);
            layer.shapes.push(arrow(vec![me, Place::ground(end)]));
            Place::over(along(end, 0.8), 0.5)
        }
        Sign::With(tag) => {
            let Some(to) = units.get(tag) else { return };
            layer.shapes.push(arrow(vec![me, Place::ground(near(*to))]));
            layer.shapes.push(Shape::new(ring_at(Place::unit(*tag, 0.0), 1.5), rgba(color)).fill(0.2, Pattern::Dots).width(0.1).shown(shown));
            Place::over(along(near(*to), 0.75), 0.5)
        }
        Sign::Hit(tag) => {
            let Some(to) = units.get(tag) else { return };
            layer.shapes.push(Shape::new(Form::Line { from: hero.map_or(Place::over(from, 1.3), |tag| Place::unit(tag, 1.3)), to: Place::unit(*tag, 1.3), arch: 0.9 }, rgba(color)).dashes(0.5, 0.35, 5.0).width(0.09).glow(1.3).shown(shown));
            // two of them can be for the same enemy: one ring in the other
            layer.shapes.push(Shape::new(ring_at(Place::unit(*tag, 0.0), 1.2 + 0.25 * k as f32), rgba(color)).dashes(0.9, 0.5, -1.2).width(0.13).glow(1.3).shown(shown));
            let _ = to;
            let off = view.nearer(1.9 + 0.25 * k as f32);
            Place { at: [off[0], off[1], 0.1], unit: *tag }
        }
        Sign::Own => {
            layer.shapes.push(Shape::new(ring_at(me, 1.8), rgba(color)).fill(0.25, Pattern::Hatch).width(0.12).glow(1.3).shown(shown));
            let off = view.nearer(2.5);
            hero.map_or(Place::ground([from[0] + off[0], from[1] + off[1]]), |tag| Place { at: [off[0], off[1], 0.1], unit: tag })
        }
        Sign::Way(points) => {
            let long: f32 = points.windows(2).map(|two| far(two[0], two[1])).sum();
            let Some(end) = points.last().copied() else { return };
            if long < 1.5 {
                layer.shapes.push(Shape::new(ring_at(Place::ground(end), 1.6), rgba(color)).dashes(0.7, 0.4, 0.8).width(0.13).glow(1.2).shown(shown));
            } else {
                layer.shapes.push(arrow(points.iter().map(|at| Place::ground(*at)).collect()));
            }
            let off = view.nearer(if long < 1.5 { 2.3 } else { 1.0 });
            Place::ground([end[0] + off[0], end[1] + off[1]])
        }
    };
    layer.word(place, word, color, 13.5, true, shown.max(0.6));
}
fn became(one: &choice::Outcome) -> String {
    let life = format!("{:.0} % здоровья", 100.0 * one.left);
    match one.died {
        0 if one.left < 0.01 => "едва жив".to_owned(),
        0 => format!("выжил, {life}"),
        died if died == one.times => "погиб".to_owned(),
        died => format!("погиб в {died} из {}", one.times),
    }
}
/// The worth as it is written: how many heroes' lives the trade was good for.
fn worth(value: f32) -> String {
    let value = (value * 10.0).round() / 10.0;
    if value == 0.0 { "0".to_owned() } else { format!("{}{:.1}", if value > 0.0 { "+" } else { "−" }, value.abs()).replace('.', ",") }
}

/// In the panel of the analysis: the way in. `faces` of the heroes one has chosen there say whose decisions.
pub fn entry(ui: &mut egui::Ui, engine: &mut Engine, p: &Palette) {
    if !engine.lessons.match_.recording {
        return;
    }
    let chosen = engine.ar.fight.chosen;
    let known = engine.ar.fight.known.clone();
    let moments = known.as_ref().map(|known| engine.lessons.choice.moments(known, chosen)).unwrap_or_default();
    ui.add_space(8.0);
    ui.label(kit::semibold("Решения", 13.5).color(p.text));
    let now = engine.position().unwrap_or(0.0) as u32;
    let mut go = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if known.is_some() {
            ui.add_enabled_ui(!moments.is_empty(), |ui| {
                let button = kit::button(ui, Some(icons::GIT_FORK), &format!("Решать: {}", moments.len()), false);
                if kit::tip(button, "Решающие моменты матча", None, Some("Матч остановится, вы выберете, что делать, а движок сыграет ваш вариант и покажет, к чему ведут остальные. Щелчок по лицу выше оставляет решения одного героя")).clicked() {
                    go = Some(moments.iter().find(|moment| moment.at > now).or(moments.first()).copied().ok_or(String::new()));
                }
            });
        }
        {
            let button = kit::button(ui, Some(icons::MAP_PIN), "Варианты отсюда", false);
            if kit::tip(button, "Что можно сделать в этот момент", None, Some("За героя, выбранного щелчком по лицу, или за того, на кого смотрите")).clicked() {
                let one = if chosen.count_ones() == 1 { chosen.trailing_zeros() as u8 } else { engine.tactics.player };
                go = Some(if one == 0 { Err("Выберите героя щелчком по лицу".to_owned()) } else { choice::here(engine, one) });
            }
        }
    });
    let mut by_ai = engine.lessons.choice.by_ai;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let label = ui.add(egui::Label::new(RichText::new("Остальные").size(12.5).color(p.text_secondary)).sense(Sense::hover()));
        let about = "Как в матче: девять других делают то же, что в записи. Исход матча точный, но на другое решение никто не ответит.\nИИ игры: они отвечают на ваше решение, но это уже не бой тех же людей. Каждый вариант играется три раза с разной случайностью";
        kit::tip(label, "Кто ведёт остальных", None, Some(about));
        kit::segmented(ui, "choice-others", &mut by_ai, &[(false, "Как в матче", None), (true, "ИИ игры", None)]);
    });
    if by_ai != engine.lessons.choice.by_ai {
        if let Err(why) = choice::others(engine, by_ai) {
            engine.refused = Some((why, std::time::Instant::now()));
        }
    }
    if let Some(go) = go {
        begin(engine, go);
    }
}
fn begin(engine: &mut Engine, moment: Result<Moment, String>) {
    if let Err(why) = moment.and_then(|moment| choice::begin(engine, moment)) {
        engine.refused = Some((why, std::time::Instant::now()));
    }
}
/// The moments on the way through the match in the strip below.
pub fn on_the_way(ui: &egui::Ui, engine: &mut Engine, rect: Rect) {
    let Some(known) = engine.ar.fight.known.clone().filter(|_| engine.lessons.choice.is_on()) else { return };
    let (p, chosen, loops) = (kit::pal(ui), engine.ar.fight.chosen, engine.loops.max(1) as f32);
    let now = engine.lessons.choice.moment;
    for moment in engine.lessons.choice.moments(&known, chosen) {
        let at = Pos2::new(rect.left() + rect.width() * (moment.at as f32 / loops).min(1.0), rect.top() - 5.0);
        let (size, color) = if now == Some(moment) { (5.0, p.gold) } else { (3.0, p.text_secondary) };
        let corners = [Vec2::new(0.0, -size), Vec2::new(size, 0.0), Vec2::new(0.0, size), Vec2::new(-size, 0.0)].map(|off| at + off);
        ui.painter().add(egui::Shape::convex_polygon(corners.to_vec(), color, Stroke::NONE));
    }
}

#[derive(Default)]
struct Said {
    take: Option<usize>,
    go: Option<Moment>,
    own: bool,
    leave: bool,
}
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_ref().filter(|engine| engine.lessons.choice.is_on() && engine.ar.fight.room.is_positive()) else { return };
    let Some(moment) = engine.lessons.choice.moment else { return };
    let p = ui::palette_of(app);
    let face = engine_ui::picture(context, app, moment.player.into(), false);
    let Some(engine) = &mut app.engine else { return };
    let room = engine.ar.fight.room;
    let known = engine.ar.fight.known.clone();
    let moments = known.as_ref().map(|known| engine.lessons.choice.moments(known, engine.ar.fight.chosen)).unwrap_or_default();
    let progress = choice::progress(engine);
    let mut said = Said::default();
    if !context.wants_keyboard_input() {
        for (k, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5].into_iter().enumerate() {
            if k < engine.lessons.choice.all.len() && context.input(|input| input.key_pressed(key)) {
                said.take = Some(k);
            }
        }
    }
    let mut hovered = None;
    // one can pull it aside when it lies over the hero
    egui::Area::new(egui::Id::new("ar choices")).order(egui::Order::Middle).default_pos(room.left_top() + Vec2::new(12.0, 0.0)).constrain_to(room).show(context, |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 6.0;
            head(ui, engine, moment, face, &moments, &p, &mut said);
            let tall = (room.height() - 90.0).max(160.0);
            egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).show(ui, |ui| {
                ui.set_width(WIDTH);
                let name = |player: u8| known.as_ref().and_then(|known| known.holo.people.iter().find(|one| one.place == player)).map_or_else(|| engine.lessons.match_.names[usize::from(player)].clone(), |one| one.hero.clone());
                body(ui, &engine.lessons.choice, moment, progress, &name, &p, &mut said, &mut hovered);
            });
        });
    });
    engine.lessons.choice.hovered = hovered;
    if let Some(k) = said.take {
        choice::choose(engine, k);
    }
    if said.own {
        choice::play_it(engine);
    }
    if said.leave {
        choice::leave(engine);
    }
    if let Some(moment) = said.go {
        begin(engine, Ok(moment));
    }
}
fn head(ui: &mut egui::Ui, engine: &Engine, moment: Moment, face: Option<egui::TextureId>, moments: &[Moment], p: &Palette, said: &mut Said) {
    let choices = &engine.lessons.choice;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
        if let Some(texture) = face {
            egui::Image::new((texture, rect.size())).corner_radius(7).paint_at(ui, rect);
        }
        ui.painter().rect_stroke(rect, 7.0, Stroke::new(1.5_f32, ui::team_color(p, moment.player <= 5)), StrokeKind::Inside);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(kit::semibold("Что сделать?", 15.0).color(p.text));
            let why = match moment.why {
                Why::Death | Why::Here => "",
                Why::Dive => " · на героя заходят",
                Why::Heroic => " · перелом боя",
                Why::Opening => " · перед боем",
            };
            ui.label(RichText::new(format!("{}{why}", crate::engine_lessons::time(engine, moment.at))).size(12.0).color(p.text_secondary));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if kit::icon_button_sized(ui, icons::X, 26.0, false, true, "Закончить", None, Some("Матч вернётся к записи")).clicked() {
                said.leave = true;
            }
            if let Some(k) = moments.iter().position(|one| *one == moment) {
                if kit::icon_button_sized(ui, icons::CARET_RIGHT, 26.0, false, k + 1 < moments.len(), "Следующее решение", None, None).clicked() {
                    said.go = moments.get(k + 1).copied();
                }
                ui.label(RichText::new(format!("{}/{}", k + 1, moments.len())).size(12.0).color(p.text_secondary));
                if kit::icon_button_sized(ui, icons::CARET_LEFT, 26.0, false, k > 0, "Предыдущее решение", None, None).clicked() {
                    said.go = k.checked_sub(1).and_then(|k| moments.get(k)).copied();
                }
            }
        });
    });
    if choices.score[1] > 0 {
        ui.label(RichText::new(format!("Хороших решений: {} из {}", choices.score[0], choices.score[1])).size(12.0).color(p.text_secondary));
    }
}
#[allow(clippy::too_many_arguments)]
fn body(ui: &mut egui::Ui, choices: &Choices, moment: Moment, progress: Option<(usize, usize)>, name: &impl Fn(u8) -> String, p: &Palette, said: &mut Said, hovered: &mut Option<usize>) {
    if choices.is_on_its_way() {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(16.0));
            ui.label(RichText::new("Матч идёт к этому моменту").size(12.5).color(p.text_secondary));
        });
        return;
    }
    let is_told = matches!(choices.phase, Phase::Plays | Phase::Shown);
    if is_told {
        verdict(ui, choices, p);
    } else {
        stand(ui, &choices.stand, name, p);
    }
    ui.add_space(4.0);
    let order: Vec<usize> = if is_told { choices.ranked() } else { (0..choices.all.len()).collect() };
    let most = choices.outcomes.iter().map(|one| one.worth.abs()).fold(0.5, f32::max);
    for k in order {
        let response = if is_told { result(ui, choices, k, most, p) } else { option(ui, choices, k, p) };
        if response.hovered() {
            *hovered = Some(k);
        }
        if response.clicked() {
            said.take = Some(k);
        }
    }
    ui.add_space(2.0);
    if let Some((done, all)) = progress {
        ui.add(egui::ProgressBar::new(done as f32 / all.max(1) as f32).desired_height(5.0).fill(p.accent));
        let text = if choices.answer.is_some() { "Ответ принят. Движок досчитывает варианты" } else { "Движок просчитывает варианты. Отвечать можно уже сейчас" };
        ui.label(RichText::new(text).size(12.0).color(p.text_secondary));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    if matches!(choices.phase, Phase::Shown) {
        if let Some(was) = fate(moment) {
            ui.label(RichText::new(was).size(12.0).color(p.text_secondary));
        }
    }
    if is_told {
        ui.horizontal(|ui| {
            if kit::button(ui, Some(icons::GAME_CONTROLLER), "Сыграть самому", false).clicked() {
                said.own = true;
            }
            let others = if choices.by_ai { "Остальных девятерых ведёт ИИ игры, поэтому они отвечают на решение. Каждый вариант сыгран три раза с разной случайностью, число среднее" } else { "Остальные девять делают то же, что в матче, и на другое решение не отвечают" };
            let about = format!("Герой все 8 секунд делает выбранное, а после нажатой кнопки продолжает как в матче. {others}. Это расчёт движка, а не то, как сыграли бы эти же люди.\nЧисло справа: насколько размен лучше для своей стороны. Живой герой стоит 1, его полное здоровье ещё 1");
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, icons::INFO, FontId::proportional(17.0), p.text_secondary);
            kit::tip(response, "Как это посчитано", None, Some(&about));
        });
    }
}
fn fate(moment: Moment) -> Option<String> {
    let after = told(moment.then.saturating_sub(moment.at) as f32 / 16.0);
    match moment.why {
        Why::Death => Some(format!("В матче герой погиб через {after} с")),
        Why::Dive => Some(format!("В матче враг добрался до героя через {after} с")),
        Why::Heroic => Some("В матче героическая так и осталась ненажатой".to_owned()),
        Why::Opening => Some("В матче герой начал этот бой".to_owned()),
        Why::Here => None,
    }
}
fn verdict(ui: &mut egui::Ui, choices: &Choices, p: &Palette) {
    let Some(answer) = choices.answer else { return };
    let ranked = choices.ranked();
    let Some(best) = ranked.first().copied() else { return };
    let (icon, color, text) = if choices.is_all_the_same() {
        (icons::EQUALS, p.text_secondary, "Здесь выбор почти не менял исхода".to_owned())
    } else if answer == best {
        (icons::TROPHY, p.success, "Лучший из вариантов".to_owned())
    } else if choices.is_good(answer) {
        (icons::CHECK_CIRCLE, p.success, "Хорошее решение, почти наравне с лучшим".to_owned())
    } else {
        (icons::ARROW_FAT_LINES_UP, p.gold, format!("Есть лучше: {}", choices.all[best].label))
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        ui.label(RichText::new(icon).size(18.0).color(color));
        ui.add(egui::Label::new(kit::semibold(text, 13.5).color(p.text)).wrap());
    });
}
/// How it stands, in pairs: the own side's number and the other one's.
fn stand(ui: &mut egui::Ui, stand: &Stand, name: &impl Fn(u8) -> String, p: &Palette) {
    let tone = |own: f32, other: f32| if own > other { p.success } else if own < other { p.danger } else { p.text };
    let names = |all: &[u8]| if all.is_empty() { "нет".to_owned() } else { all.iter().map(|player| name(*player)).collect::<Vec<_>>().join(", ") };
    let mut rows: Vec<(&str, &str, String, Color32, String)> = Vec::new();
    let [own, other] = [stand.near[0].len(), stand.near[1].len()];
    rows.push((icons::USERS, "Рядом", format!("{own} на {other}"), tone(own as f32, other as f32), format!("Живые герои в 20 клетках.\nСвои: {}\nВраги: {}", names(&stand.near[0]), names(&stand.near[1]))));
    let part = |k: usize| 100.0 * stand.life[k] / stand.near[k].len().max(1) as f32;
    rows.push((icons::HEART, "Здоровье", if stand.near[1].is_empty() { format!("{:.0} %", part(0)) } else { format!("{:.0} : {:.0} %", part(0), part(1)) }, if stand.near[1].is_empty() { p.text } else { tone(part(0), part(1)) }, "Среднее здоровье тех, кто рядом: свои и враги".to_owned()));
    let [own, other] = [stand.heroics[0].len(), stand.heroics[1].len()];
    rows.push((icons::STAR, "Героические", format!("{own} : {other}"), tone(own as f32, other as f32), format!("Готовы прямо сейчас.\nУ своих: {}\nУ врагов: {}", names(&stand.heroics[0]), names(&stand.heroics[1]))));
    rows.push((icons::TREND_UP, "Уровень", format!("{} : {}", stand.level[0], stand.level[1]), tone(stand.level[0] as f32, stand.level[1] as f32), "Уровень команды: своей и вражеской".to_owned()));
    rows.push((icons::SKULL, "Мертвы", format!("{} : {}", stand.dead[0], stand.dead[1]), tone(stand.dead[1] as f32, stand.dead[0] as f32), "Сколько героев сейчас не на поле: своих и чужих".to_owned()));
    rows.push((icons::CROSSHAIR, "Под атакой", match stand.threats.len() { 0 => "нет".to_owned(), n => format!("{n}") }, if stand.threats.is_empty() { p.success } else { p.danger }, format!("Враги, которые достают героя обычной атакой там, где он стоит: {}", names(&stand.threats))));
    if let Some((healer, apart, reach)) = stand.healer {
        let is_out = reach.is_some_and(|reach| apart > reach);
        rows.push((icons::FIRST_AID, "Хилер", told(apart), if is_out { p.danger } else { p.success }, format!("{}: расстояние в клетках{}", name(healer), reach.map_or(String::new(), |reach| format!(", лечение достаёт на {}", told(reach))))));
    }
    if let Some(apart) = stand.tower {
        rows.push((icons::CASTLE_TURRET, "Своя башня", format!("{apart:.0}"), p.text, "Клеток до ближайшей своей постройки, которая стреляет".to_owned()));
    }
    egui::Grid::new("choice stand").num_columns(2).spacing(Vec2::new(8.0, 4.0)).show(ui, |ui| {
        for (k, (icon, label, value, color, about)) in rows.into_iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(Vec2::new((WIDTH - 8.0) / 2.0, 26.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 6.0, p.control);
            painter.text(Pos2::new(rect.left() + 13.0, rect.center().y), Align2::CENTER_CENTER, icon, FontId::proportional(14.0), p.text_secondary);
            kit::line(painter, Pos2::new(rect.left() + 25.0, rect.center().y), label, FontId::proportional(12.0), p.text_secondary, 76.0);
            painter.text(Pos2::new(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, value, FontId::new(12.5, theme::semibold()), color);
            kit::tip(response, label, None, Some(&about));
            if k % 2 == 1 {
                ui.end_row();
            }
        }
    });
    if !stand.guards.is_empty() {
        ui.add(egui::Label::new(RichText::new(format!("Готовая защита: {}", stand.guards.join(", "))).size(12.0).color(p.text_secondary)).wrap());
    }
}
fn row(ui: &mut egui::Ui, choices: &Choices, k: usize, tall: f32, is_free: bool, p: &Palette) -> (Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(WIDTH, tall), if is_free { Sense::click() } else { Sense::hover() });
    let is_chosen = choices.answer == Some(k);
    let fill = if is_chosen { p.accent_soft } else if response.hovered() { p.control_hover } else { p.control };
    ui.painter().rect(rect, 7.0, fill, Stroke::new(1.0_f32, if is_chosen { p.accent } else { p.stroke }), StrokeKind::Inside);
    let badge = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.top() + 18.0), Vec2::splat(22.0));
    ui.painter().rect_filled(badge, 6.0, color(k));
    ui.painter().text(badge.center(), Align2::CENTER_CENTER, k + 1, FontId::new(13.0, theme::semibold()), Color32::from_rgb(12, 16, 24));
    (rect, response)
}
fn option(ui: &mut egui::Ui, choices: &Choices, k: usize, p: &Palette) -> egui::Response {
    let is_free = choices.answer.is_none() && !choices.is_refused(k);
    let (rect, response) = row(ui, choices, k, 36.0, is_free, p);
    let one = &choices.all[k];
    let color = if choices.is_refused(k) { p.text_tertiary } else { p.text };
    ui.painter().text(Pos2::new(rect.left() + 44.0, rect.center().y), Align2::CENTER_CENTER, one.icon, FontId::proportional(16.0), p.text_secondary);
    kit::line(&ui.painter().with_clip_rect(rect), Pos2::new(rect.left() + 58.0, rect.center().y), &one.label, FontId::proportional(13.0), color, rect.width() - 66.0);
    if choices.is_refused(k) {
        return kit::tip(response, &one.label, None, Some("Сейчас не нажать"));
    }
    response.on_hover_text(&one.label)
}
/// A choice with what became of it: the bar goes from the middle, to the right it was good for the own side.
fn result(ui: &mut egui::Ui, choices: &Choices, k: usize, most: f32, p: &Palette) -> egui::Response {
    let (rect, response) = row(ui, choices, k, 58.0, matches!(choices.phase, Phase::Shown), p);
    let (one, outcome) = (&choices.all[k], &choices.outcomes[k]);
    let painter = ui.painter().with_clip_rect(rect);
    let number = worth(outcome.worth);
    let tone = if choices.is_all_the_same() { p.text } else if choices.is_good(k) { p.success } else if outcome.worth <= -0.05 { p.danger } else { p.text };
    painter.text(Pos2::new(rect.right() - 10.0, rect.top() + 18.0), Align2::RIGHT_CENTER, &number, FontId::new(15.0, theme::semibold()), tone);
    kit::line(&painter, Pos2::new(rect.left() + 36.0, rect.top() + 12.0), &one.label, FontId::new(12.5, theme::semibold()), p.text, rect.width() - 92.0);
    let mut more = became(outcome);
    if one.was {
        more = format!("{} · {more}", if choices.by_ai { "Так герой поступил в матче" } else { "Так было в матче" });
    }
    kit::line(&painter, Pos2::new(rect.left() + 36.0, rect.top() + 28.0), &more, FontId::proportional(11.5), p.text_secondary, rect.width() - 92.0);
    let bar = Rect::from_min_max(Pos2::new(rect.left() + 10.0, rect.bottom() - 13.0), Pos2::new(rect.right() - 10.0, rect.bottom() - 8.0));
    painter.rect_filled(bar, 2.5, p.stroke);
    let x = |value: f32| bar.center().x + bar.width() / 2.0 * (value / most).clamp(-1.0, 1.0);
    painter.rect_filled(Rect::from_x_y_ranges(x(0.0).min(x(outcome.worth))..=x(0.0).max(x(outcome.worth)).max(x(0.0) + 1.5), bar.y_range()), 2.5, color(k));
    // how much one time through differs from another
    painter.line_segment([Pos2::new(x(outcome.least), bar.center().y), Pos2::new(x(outcome.most), bar.center().y)], Stroke::new(1.0_f32, p.text));
    let about = format!(
        "{}\nПотери: своих {}, врагов {}\nУрон героя по героям: {:.0}\nРазмен: {} (от {} до {}){}", more, told(outcome.lost[0]), told(outcome.lost[1]), outcome.damage, number, worth(outcome.least), worth(outcome.most),
        if matches!(choices.phase, Phase::Shown) { "\nЩелчок: посмотреть этот вариант" } else { "" }
    );
    kit::tip(response, &one.label, None, Some(&about))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_worth_is_told_with_its_sign() {
        assert_eq!((worth(1.24), worth(-0.31), worth(0.02), worth(-0.04)), ("+1,2".to_owned(), "−0,3".to_owned(), "0".to_owned(), "0".to_owned()));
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
