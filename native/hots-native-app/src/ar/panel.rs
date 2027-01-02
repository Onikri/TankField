//! The panel of the analysis over the match: the fights one after another with what decided each, the ten of them, and the layers' switches.
use super::fight::{self, Part, PARTS};
use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::engine_view::Engine;
use crate::theme::Palette;
use crate::ui::{self, kit};
use crate::NativeApp;
use egui_phosphor::regular as icons;
use replay_analytics::holo::Bout;

const WIDTH: f32 = 316.0;

/// The buttons of the strip, from right to left.
pub fn buttons(ui: &mut egui::Ui, engine: &mut Engine) {
    let open = engine.ar.fight.open;
    if kit::icon_button_sized(ui, icons::CUBE_FOCUS, 32.0, open, true, "AR-разбор", None, Some("Разбор тимфайтов и ошибок прямо поверх матча")).clicked() {
        engine.ar.fight.open = !open;
    }
    let open = engine.lessons.marks.open;
    if kit::icon_button_sized(ui, icons::PAINT_BRUSH, 32.0, open, true, "Рисование на карте", None, Some("Стрелки, зоны, купола, линейка, радиусы построек")).clicked() {
        engine.lessons.marks.open = !open;
    }
}

fn meta(part: Part) -> (&'static str, &'static str, &'static str) {
    match part {
        Part::Roles => (icons::TARGET, "Роли", "Кольца под ногами: танк, хилер, керри"),
        Part::Tracers => (icons::LINE_SEGMENT, "Расстояния", "Линии танк, хилер, керри. Красная: хилер не достаёт"),
        Part::Hull => (icons::POLYGON, "Построение", "Какое место занимает команда"),
        Part::Focus => (icons::CROSSHAIR, "Фокус", "Кого команда бьёт вместе и какой долей урона"),
        Part::Casts => (icons::KEYBOARD, "Кнопки", "Какие умения нажаты, куда и попали ли"),
        Part::Dives => (icons::ARROW_BEND_UP_RIGHT, "Заходы", "Кто зашёл в стрелка или хилера: спереди, с фланга, с тыла"),
        Part::Falls => (icons::SKULL, "Смерти", "Кто погиб первым и почему"),
        Part::Holds => (icons::LOCK_SIMPLE, "Контроль", "Кто сколько стоит в оглушении, немоте и корнях"),
        Part::Mistakes => (icons::WARNING, "Ошибки", "Ошибки из разбора матча там, где они случились"),
        Part::Trails => (icons::FOOTPRINTS, "Следы", "Путь за последние 8 секунд"),
        Part::Towers => (icons::CASTLE_TURRET, "Башни", "Докуда бьют постройки"),
        Part::Weapons => (icons::SWORD, "Атака", "Дальность обычной атаки героев"),
        Part::Sight => (icons::EYE, "Обзор", "Радиус обзора героев. Кусты и стены его закрывают"),
        Part::Lost => (icons::DROP, "Опыт", "Сферы опыта: сколько лежит, кто собрал, сколько потеряно на линии за минуту"),
        Part::Waves => (icons::WAVES, "Волны", "Где сходятся волны, куда и как быстро они идут, кто держит волну у своих башен"),
        Part::Camps => (icons::TENT, "Лагеря", "Какой лагерь можно брать и когда вернётся взятый"),
        Part::Ready => (icons::HOURGLASS, "Перезарядка", "Кнопки героев и сколько осталось до каждой"),
    }
}

/// What the panel wants done after it is drawn.
#[derive(Default)]
struct Said {
    go: Option<(usize, bool)>,
    analyse: bool,
}
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    if !app.engine.as_ref().is_some_and(|engine| engine.ar.fight.open && engine.ar.fight.room.is_positive() && !engine.lessons.choice.is_on()) {
        return;
    }
    let p = ui::palette_of(app);
    let faces: Vec<Option<egui::TextureId>> = (1..=10).map(|player| crate::engine_ui::picture(context, app, player, false)).collect();
    let name = app.engine.as_ref().map(|engine| engine.lessons.match_.replay.file_stem().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default();
    let progress = app.analysis.progress(&name);
    let Some(engine) = &mut app.engine else { return };
    if engine.ar.fight.renews && matches!(progress, crate::analysis::Progress::None | crate::analysis::Progress::Failed(_)) {
        engine.ar.fight.read_again();
    }
    let room = engine.ar.fight.room;
    let mut said = Said::default();
    egui::Area::new(egui::Id::new("ar analysis")).order(egui::Order::Middle).pivot(Align2::RIGHT_TOP).fixed_pos(room.right_top()).show(context, |ui| {
        kit::acrylic_frame(&p).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
            ui.set_width(WIDTH);
            head(ui, engine, &p);
            let small = engine.ar.fight.wishes.small;
            // what is under it is the minimap of the game, in the same corner
            let tall = (room.height() * 0.76 - 64.0).max(120.0);
            egui::ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).show(ui, |ui| {
                ui.set_width(WIDTH);
                if engine.ar.fight.known.is_some() {
                    fights(ui, engine, &faces, small, &p, &mut said);
                    let is_old = engine.ar.fight.known.as_ref().is_some_and(|known| known.holo.land.is_none());
                    if is_old && !small {
                        older(ui, engine.ar.fight.renews, &progress, &p, &mut said);
                    }
                } else if engine.lessons.match_.recording {
                    not_yet(ui, &progress, &p, &mut said);
                } else if !small {
                    ui.label(RichText::new("В песочнице видны роли, расстояния и построение. Остальные слои берутся из записи матча.").size(12.5).color(p.text_secondary));
                }
                if !small {
                    views(ui, engine, &p);
                    ui.add_space(8.0);
                    from_here(ui, engine, &faces, &p);
                    super::choices::entry(ui, engine, &p);
                    ui.add_space(4.0);
                    layers(ui, engine, &p);
                }
            });
        });
    });
    if let Some((number, plays)) = said.go {
        fight::go_to(engine, number, plays);
    }
    if said.analyse {
        engine.ar.fight.renews = engine.ar.fight.known.is_some();
        let (path, loops) = (engine.lessons.match_.replay.clone(), engine.loops);
        app.analysis.ask_for(&path, loops);
    }
}
fn head(ui: &mut egui::Ui, engine: &mut Engine, p: &Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icons::CUBE_FOCUS).size(18.0).color(p.accent));
        ui.label(kit::semibold("AR-разбор", 15.0).color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let overlay = &mut engine.ar.fight;
            if kit::icon_button_sized(ui, icons::X, 26.0, false, true, "Выключить", None, None).clicked() {
                overlay.open = false;
            }
            let small = overlay.wishes.small;
            if kit::icon_button_sized(ui, if small { icons::CARET_DOWN } else { icons::CARET_UP }, 26.0, false, true, if small { "Развернуть" } else { "Свернуть" }, None, None).clicked() {
                overlay.wishes.small = !small;
            }
        });
    });
}
/// This match was gone through before the lanes, the experience and the camps were counted.
fn older(ui: &mut egui::Ui, renews: bool, progress: &crate::analysis::Progress, p: &Palette, said: &mut Said) {
    ui.add_space(6.0);
    kit::layer_frame(p).show(ui, |ui| {
        ui.set_width(WIDTH - 22.0);
        if renews {
            return not_yet(ui, progress, p, said);
        }
        ui.label(RichText::new("Матч разобран до того, как появились волны, опыт и таймеры лагерей.").size(12.5).color(p.text_secondary));
        if kit::button(ui, Some(icons::ARROWS_CLOCKWISE), "Разобрать заново", false).clicked() {
            said.analyse = true;
        }
    });
}
fn not_yet(ui: &mut egui::Ui, progress: &crate::analysis::Progress, p: &Palette, said: &mut Said) {
    use crate::analysis::Progress;
    let line = |ui: &mut egui::Ui, text: &str| {
        ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
    };
    match progress {
        Progress::Goes(part) => {
            line(ui, "Матч разбирается. Можно смотреть дальше: слои появятся сами.");
            ui.add(egui::ProgressBar::new(*part).desired_height(6.0).fill(p.accent));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        Progress::Waits => line(ui, "Матч стоит в очереди на разбор."),
        Progress::None | Progress::Failed(_) => {
            if let Progress::Failed(why) = progress {
                line(ui, why);
            }
            line(ui, "Этот матч ещё не разобран. Разбор идёт несколько минут в фоне и нужен один раз.");
            if kit::button(ui, Some(icons::CHART_LINE_UP), "Разобрать матч", true).clicked() {
                said.analyse = true;
            }
        }
    }
    ui.add_space(4.0);
}
fn fights(ui: &mut egui::Ui, engine: &mut Engine, faces: &[Option<egui::TextureId>], small: bool, p: &Palette, said: &mut Said) {
    let Some(known) = engine.ar.fight.known.clone() else { return };
    let all = engine.ar.fight.listed();
    let now = engine.position().unwrap_or(0.0) as f32;
    // the one one has gone to, as long as it is not over; else the one that goes on, else the last one before
    let gone_to = engine.ar.fight.bout.filter(|k| all.contains(k) && (engine.ar.fight.is_on_its_way() || known.holo.bouts.get(*k).is_some_and(|bout| (bout.from as f32 - 80.0..bout.until as f32 + 80.0).contains(&now))));
    let shown = gone_to.or_else(|| fight::going(&known, now, None).filter(|k| all.contains(k)));
    let place = shown.and_then(|shown| all.iter().position(|k| *k == shown));
    let next = place.map_or_else(|| all.iter().position(|k| known.holo.bouts[*k].from as f32 > now), |place| (place + 1 < all.len()).then_some(place + 1));
    let last = place.map_or_else(|| all.iter().rposition(|k| (known.holo.bouts[*k].until as f32) < now), |place| place.checked_sub(1));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if kit::icon_button(ui, icons::CARET_LEFT, false, last.is_some(), "Предыдущий бой", None).clicked() {
            said.go = last.map(|k| (all[k], false));
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH - 72.0, 32.0), Sense::hover());
        let word = match place {
            Some(place) => format!("Бой {} из {} · {}", place + 1, all.len(), crate::engine_lessons::time(engine, known.holo.bouts[all[place]].from)),
            None if all.is_empty() => "Больших боёв не было".to_owned(),
            None => format!("Боёв в матче: {}", all.len()),
        };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, word, FontId::new(14.0, crate::theme::semibold()), p.text);
        if kit::icon_button(ui, icons::CARET_RIGHT, false, next.is_some(), "Следующий бой", None).clicked() {
            said.go = next.map(|k| (all[k], false));
        }
    });
    let bout = shown.map(|k| (k, &known.holo.bouts[k]));
    if small {
        return;
    }
    if let Some((number, bout)) = bout {
        score(ui, bout, p);
        for (team, text) in bout.said.iter().take(5) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::new(7.0, 17.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, crate::analysis::side_color(p, *team));
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(p.text)).wrap());
            });
        }
        ui.add_space(2.0);
        if kit::button(ui, Some(icons::PLAY), "Смотреть бой", true).clicked() {
            said.go = Some((number, true));
        }
    } else {
        ui.label(RichText::new("Стрелки ведут к боям матча. На полосе времени бои отмечены цветом победителя.").size(12.5).color(p.text_secondary));
    }
    ui.add_space(6.0);
    people(ui, engine, faces, bout.map(|one| one.1), p);
}
/// Who fell on both sides, and whose fight it was.
fn score(ui: &mut egui::Ui, bout: &Bout, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, 30.0), Sense::hover());
    let painter = ui.painter();
    let middle = rect.center();
    painter.rect_filled(rect, 6.0, p.control);
    let number = |x: f32, n: u32, color: Color32, align: Align2| painter.text(Pos2::new(x, middle.y), align, n, FontId::new(18.0, crate::theme::semibold()), color);
    // a side's kills are the other's deaths
    number(middle.x - 10.0, bout.deaths[1], p.team_blue, Align2::RIGHT_CENTER);
    number(middle.x + 10.0, bout.deaths[0], p.team_red, Align2::LEFT_CENTER);
    painter.text(middle, Align2::CENTER_CENTER, ":", FontId::proportional(16.0), p.text_secondary);
    let (word, color) = match bout.winner {
        1 => ("Выиграли синие", p.team_blue),
        2 => ("Выиграли красные", p.team_red),
        _ if bout.deaths[0] == 0 => ("Без смертей", p.text_secondary),
        _ => ("Поровну", p.text_secondary),
    };
    painter.text(Pos2::new(rect.left() + 10.0, middle.y), Align2::LEFT_CENTER, word, FontId::proportional(12.0), color);
    painter.text(Pos2::new(rect.right() - 10.0, middle.y), Align2::RIGHT_CENTER, format!("{} с", bout.until.saturating_sub(bout.from) / 16), FontId::proportional(12.0), p.text_secondary);
}
/// The ten: a press shows only this one's things. Under each what he has dealt, against the most of the ten.
fn people(ui: &mut egui::Ui, engine: &mut Engine, faces: &[Option<egui::TextureId>], bout: Option<&Bout>, p: &Palette) {
    let Some(known) = engine.ar.fight.known.clone() else { return };
    const GAP: f32 = 4.0;
    let side = ((WIDTH - 9.0 * GAP - 8.0) / 10.0).floor();
    let most = bout.map_or(0.0, |bout| bout.dealt.iter().copied().fold(0.0, f64::max));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for player in 1..=10u8 {
            if player == 6 {
                ui.add_space(8.0 - GAP);
            }
            let k = usize::from(player) - 1;
            let (place, response) = ui.allocate_exact_size(Vec2::new(side, side + 6.0), Sense::click());
            let rect = Rect::from_min_size(place.min, Vec2::splat(side));
            let is_chosen = engine.ar.fight.chosen >> player & 1 == 1;
            let is_there = bout.is_none_or(|bout| bout.players.contains(&player));
            let tint = if is_chosen || is_there && engine.ar.fight.chosen == 0 || response.hovered() { Color32::WHITE } else { Color32::from_gray(110) };
            if let Some(texture) = faces.get(k).copied().flatten() {
                egui::Image::new((texture, rect.size())).corner_radius(5).tint(tint).paint_at(ui, rect);
            }
            let color = ui::team_color(p, player <= 5);
            ui.painter().rect_stroke(rect, 5.0, Stroke::new(if is_chosen { 2.5_f32 } else { 1.0 }, if is_chosen { p.gold } else { color }), StrokeKind::Inside);
            if bout.is_some_and(|bout| bout.falls.iter().any(|fall| fall.whom == player)) {
                ui.painter().circle_filled(rect.right_top() + Vec2::new(-5.0, 5.0), 7.0, Color32::from_black_alpha(200));
                ui.painter().text(rect.right_top() + Vec2::new(-5.0, 5.0), Align2::CENTER_CENTER, icons::SKULL, FontId::proportional(10.0), Color32::WHITE);
            }
            let mut about = String::from("Щелчок: показывать только его. Ещё щелчок: снова всех");
            if let Some(bout) = bout {
                let bar = Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() + 2.0), Vec2::new(side, 4.0));
                ui.painter().rect_filled(bar, 2.0, p.control);
                ui.painter().rect_filled(Rect::from_min_size(bar.min, Vec2::new(side * (bout.dealt[k] / most.max(1.0)) as f32, 4.0)), 2.0, color);
                about = format!("Урон по героям {:.0}, получил {:.0}, вылечил {:.0}\n{about}", bout.dealt[k], bout.taken[k], bout.healed[k]);
            }
            let name = known.holo.people.iter().find(|one| one.place == player).map_or("", |one| one.hero.as_str());
            if kit::tip(response, name, None, Some(&about)).clicked() {
                engine.ar.fight.chosen ^= 1 << player;
            }
        }
    });
}
/// What one looks at, each with its layers: a press puts the others away.
const VIEWS: [(&str, &str, &str, &[Part]); 4] = [
    (icons::SWORD, "Бой", "Кого бьют, какие кнопки нажаты, кто зашёл и кто погиб", &[Part::Roles, Part::Focus, Part::Casts, Part::Dives, Part::Falls, Part::Holds]),
    (icons::POLYGON, "Позиции", "Кто где стоит: роли, расстояния, построение, дальность атаки, обзор", &[Part::Roles, Part::Tracers, Part::Hull, Part::Weapons, Part::Sight]),
    (icons::MAP_TRIFOLD, "Карта", "Волны, опыт, лагеря и башни", &[Part::Lost, Part::Waves, Part::Camps, Part::Towers]),
    (icons::WARNING, "Ошибки", "Что пошло не так: ошибки, заходы, смерти и путь к ним", &[Part::Mistakes, Part::Dives, Part::Falls, Part::Trails]),
];
pub fn view(name: &str) -> Option<[bool; PARTS.len()]> {
    let parts = VIEWS.iter().find(|view| view.1 == name)?.3;
    Some(PARTS.map(|part| parts.contains(&part)))
}
fn views(ui: &mut egui::Ui, engine: &mut Engine, p: &Palette) {
    let overlay = &mut engine.ar.fight;
    let knows = overlay.known.is_some();
    ui.add_space(10.0);
    ui.label(kit::semibold("Что показать", 13.5).color(p.text));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let width = (WIDTH - 18.0) / 4.0;
        for (icon, name, about, parts) in VIEWS {
            let is_on = PARTS.iter().all(|part| overlay.wishes.on[*part as usize] == parts.contains(part));
            let is_there = knows || parts.iter().any(|part| part.is_live());
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 58.0), if is_there { Sense::click() } else { Sense::hover() });
            let fill = if is_on { p.accent_soft } else if response.hovered() && is_there { p.control_hover } else { p.control };
            ui.painter().rect(rect, 8.0, fill, Stroke::new(1.0_f32, if is_on { p.accent } else { p.stroke }), StrokeKind::Inside);
            let color = if !is_there { p.text_tertiary } else if is_on { p.text } else { p.text_secondary };
            ui.painter().text(rect.center_top() + Vec2::new(0.0, 21.0), Align2::CENTER_CENTER, icon, FontId::proportional(21.0), if is_on { p.accent } else { color });
            ui.painter().text(rect.center_bottom() - Vec2::new(0.0, 13.0), Align2::CENTER_CENTER, name, FontId::proportional(12.5), color);
            // once more: nothing at all, the plain match
            if kit::tip(response, name, None, Some(about)).clicked() {
                overlay.wishes.on = PARTS.map(|part| !is_on && parts.contains(&part));
            }
        }
    });
}
/// What can be done with the moment that is shown: play it oneself, or make a training of it.
fn from_here(ui: &mut egui::Ui, engine: &mut Engine, faces: &[Option<egui::TextureId>], p: &Palette) {
    if !engine.lessons.match_.recording {
        return;
    }
    ui.label(kit::semibold("С этого момента", 13.5).color(p.text));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let play = kit::button(ui, Some(icons::GAME_CONTROLLER), "Сыграть", false);
        let play = kit::tip(play, "Сыграть отсюда", None, Some("Вы берёте героя, остальных ведёт ИИ. Матч можно вернуть к записи в любой момент."));
        egui::Popup::menu(&play).width(210.0).show(|ui| {
            kit::menu_heading(ui, "За кого играть");
            for player in 1..=10u8 {
                let name = engine.lessons.match_.names[usize::from(player)].clone();
                if name.is_empty() {
                    continue;
                }
                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(190.0), 30.0), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 5.0, p.control_hover);
                }
                let face = Rect::from_center_size(rect.left_center() + Vec2::new(18.0, 0.0), Vec2::splat(22.0));
                if let Some(texture) = faces.get(usize::from(player) - 1).copied().flatten() {
                    egui::Image::new((texture, face.size())).corner_radius(5).paint_at(ui, face);
                }
                ui.painter().rect_stroke(face, 5.0, Stroke::new(1.5_f32, ui::team_color(p, player <= 5)), StrokeKind::Inside);
                ui.painter().text(rect.left_center() + Vec2::new(38.0, 0.0), Align2::LEFT_CENTER, &name, FontId::proportional(13.5), p.text);
                if response.clicked() {
                    if let Err(why) = crate::engine_lessons::enter::enter(engine, player, None) {
                        engine.refused = Some((why, std::time::Instant::now()));
                    }
                    ui.close();
                }
            }
        });
        let make = kit::button(ui, Some(icons::PUZZLE_PIECE), "Сделать тренировку", false);
        if kit::tip(make, "Сделать тренировку", None, Some("Все герои и войска, как они стоят сейчас, станут сценарием. Останется задать цель.")).clicked() {
            // the editor's own windows take its place
            engine.ar.fight.open = false;
            crate::engine_lessons::builder::open(engine);
        }
    });
}
/// The layers one by one, for who wants other ones than a view has.
fn layers(ui: &mut egui::Ui, engine: &mut Engine, p: &Palette) {
    let count = engine.ar.fight.wishes.on.iter().filter(|on| **on).count();
    egui::CollapsingHeader::new(RichText::new(format!("Слои по одному · включено {count}")).size(12.5).color(p.text_secondary)).id_salt("ar layers one by one").default_open(false).show(ui, |ui| one_by_one(ui, engine, p));
}
fn one_by_one(ui: &mut egui::Ui, engine: &mut Engine, p: &Palette) {
    let overlay = &mut engine.ar.fight;
    let knows = overlay.known.is_some();
    for (name, parts) in [("Бой", &PARTS[..8]), ("Матч", &PARTS[8..])] {
        ui.add_space(8.0);
        ui.label(RichText::new(name).size(12.0).color(p.text_tertiary));
        egui::Grid::new(("ar layers", name)).spacing(Vec2::new(6.0, 5.0)).show(ui, |ui| {
            for (k, part) in parts.iter().enumerate() {
                let (icon, name, about) = meta(*part);
                let on = overlay.has(*part);
                if chip(ui, icon, name, about, on, knows || part.is_live(), p) {
                    overlay.wishes.on[*part as usize] = !on;
                }
                if k % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    }
    if knows {
        ui.add_space(8.0);
        kit::switch_row(ui, icons::SWORD, "Листать и мелкие стычки", &mut overlay.wishes.all);
    }
}
fn chip(ui: &mut egui::Ui, icon: &str, name: &str, about: &str, on: bool, is_there: bool, p: &Palette) -> bool {
    let size = Vec2::new((WIDTH - 34.0) / 3.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(size, if is_there { Sense::click() } else { Sense::hover() });
    let fill = match (on && is_there, response.hovered() && is_there) {
        (true, _) => p.accent_soft,
        (_, true) => p.control_hover,
        _ => p.control,
    };
    ui.painter().rect(rect, 6.0, fill, Stroke::new(1.0_f32, if on && is_there { p.accent } else { p.stroke }), StrokeKind::Inside);
    let color = if !is_there { p.text_tertiary } else if on { p.text } else { p.text_secondary };
    ui.painter().text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::CENTER_CENTER, icon, FontId::proportional(14.0), color);
    kit::line(&ui.painter().with_clip_rect(rect), Pos2::new(rect.left() + 26.0, rect.center().y), name, FontId::proportional(12.0), color, rect.width() - 28.0);
    kit::tip(response, name, None, Some(about)).clicked()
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
