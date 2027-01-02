//! One player over all his matches in the team's base: how he plays now against before, his heroes and maps, and what the deep reports have found.
use super::base::{self, Key};
use super::numbers::{mean, over, split, unit_text, Digest, Game, Metric, Over, Sum};
use super::page::{empty, fight, hero_name, matches_word, part_name, Memo, Page, Who};
use super::{Do, State, Teams, Then};
use crate::analysis::{line, run};
use crate::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::theme::Palette;
use crate::ui::kit;
use crate::{hero_catalog, NativeApp};
use egui_phosphor::regular as icons;
use hots_replay_card::Mode;
use hots_room::team::wire::{Team, What};
use std::collections::HashMap;

/// So many of the last matches are set against those before.
const LAST: usize = 10;
/// A change by less (in per cent) is no news: it is neither good nor bad.
const SEEN: f64 = 5.0;
/// The deep reports of so many of them are looked into.
const DEEP: usize = 20;
/// So many reports come from the server at a time.
const AT_ONCE: usize = 2;

pub struct Profile {
    nick: String,
    metric: Metric,
    mode: Option<Mode>,
    /// His hero, by the unit or, where the replay does not tell it, by the name.
    hero: Option<String>,
    digests: HashMap<Key, Option<Digest>>,
    games: Memo<(u32, u64, Option<Mode>, Option<String>), Vec<Game>>,
}
fn hero_key(game: &Game) -> String {
    game.player().unit.clone().unwrap_or_else(|| game.player().hero.clone())
}
fn hero_title(key: &str) -> String {
    hero_catalog::hero(hero_catalog::index_by_unit_type(key)).map_or_else(|| key.to_owned(), |hero| hero.name.to_owned())
}
impl Profile {
    pub fn of(nick: String) -> Self {
        Self { nick, metric: Metric::Kda, mode: None, hero: None, digests: HashMap::new(), games: Memo::default() }
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({ "metric": format!("{:?}", self.metric), "digests": self.digests.values().filter(|one| one.is_some()).count(), "looked": self.digests.len() })
    }
    /// False: it is left.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, teams: &Teams, team: &Team, page: &mut Page, p: &Palette, acts: &mut Vec<Do>) -> bool {
        let who = Who::of(team, &self.nick);
        let Some(base) = teams.bases.get(&team.id) else { return false };
        let games_of = |mode: Option<Mode>, hero: &Option<String>| {
            let mut games: Vec<Game> = base.rows.iter().filter(|(_, row)| mode.is_none_or(|mode| row.card.mode == mode)).filter_map(|(key, row)| Some(Game { key: *key, card: row.card.clone(), at: who.place(&row.card)? })).collect();
            games.retain(|game| hero.as_ref().is_none_or(|hero| hero_key(game) == *hero));
            super::numbers::sort(&mut games);
            games
        };
        let games = self.games.of((team.id, teams.turn, self.mode, self.hero.clone()), || games_of(self.mode, &self.hero));
        let mut stays = true;
        let person = team.people.iter().find(|person| Some(person.id) == who.person);
        ui.horizontal(|ui| {
            stays = !kit::icon_button(ui, icons::ARROW_LEFT, false, true, "Назад", None).clicked();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(kit::semibold(&who.title, 22.0).color(p.text));
                let part = person.map_or("", |person| part_name(person.part));
                let nicks = if who.person.is_some() { format!("{part}  ·  {}", who.nicks.join(", ")) } else { "Не из вашей команды".to_owned() };
                ui.label(RichText::new(nicks).size(12.5).color(p.text_secondary));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::ComboBox::from_id_salt("profile mode").width(170.0).selected_text(self.mode.map_or("Все режимы", base::mode_name)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.mode, None, "Все режимы");
                    for mode in base::MODES {
                        ui.selectable_value(&mut self.mode, Some(mode), base::mode_name(mode));
                    }
                });
                if let Some(hero) = self.hero.clone() {
                    if kit::button(ui, Some(icons::X), &hero_title(&hero), false).on_hover_text("Снова все герои").clicked() {
                        self.hero = None;
                    }
                }
            });
        });
        ui.add_space(10.0);
        if games.is_empty() {
            empty(ui, icons::USER_FOCUS, "Матчей этого игрока с такими условиями в базе нет.", p);
            return stays;
        }
        self.look_deeper(ui, teams, &games, base, acts);
        egui::ScrollArea::vertical().id_salt("team profile").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            self.tiles(ui, &games, p);
            ui.add_space(12.0);
            self.chart(ui, &games, p, acts);
            ui.add_space(16.0);
            self.deep(ui, app, teams, &games, p, acts);
            ui.add_space(16.0);
            ui.columns(2, |columns| {
                self.heroes(&mut columns[0], app, page, &games, p);
                maps(&mut columns[1], &games, p);
            });
            ui.add_space(16.0);
            title(ui, "Последние матчи", p);
            recent(ui, app, page, teams, team, &games, p, acts);
        });
        stays
    }

    fn tiles(&mut self, ui: &mut egui::Ui, games: &[Game], p: &Palette) {
        let all = Sum::of(games.iter());
        let last = Sum::of(games.iter().take(LAST));
        let before = Sum::of(games.iter().skip(LAST));
        let is_told = games.len() >= LAST + 5; // less than that says nothing about a change
        let wide = (ui.available_width() - 5.0 * 10.0) / 6.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let share = |sum: &Sum| sum.share();
            let ended = format!("побед {}, поражений {}", all.wins, all.ended - all.wins);
            tile(ui, wide, "Матчи", &all.games.to_string(), &ended, None, false, p);
            let changed = share(&last).zip(share(&before)).filter(|_| is_told).map(|(new, old)| (format!("{:+.0} п. п.", new - old).replace('-', "−"), new > old, (new - old).abs() >= SEEN));
            tile(ui, wide, "Победы", &share(&all).map_or("–".to_owned(), |share| format!("{share:.0} %")), &format!("за последние {LAST}: {}", share(&last).map_or("–".to_owned(), |share| format!("{share:.0} %"))), changed, false, p);
            for metric in [Metric::Kda, Metric::Deaths, Metric::Damage, Metric::Dead] {
                let of = |sum: &Sum| sum.means.get(&metric).copied();
                let changed = of(&last).zip(of(&before)).filter(|(_, old)| is_told && old.abs() > 1e-6).map(|(new, old)| {
                    let part = 100.0 * (new / old - 1.0);
                    (format!("{part:+.0} %").replace('-', "−"), (new > old) != metric.less_is_better(), part.abs() >= SEEN)
                });
                let text = |sum: &Sum| of(sum).map_or("–".to_owned(), |value| metric.text(value));
                if tile(ui, wide, metric.title(), &text(&all), &format!("за последние {LAST}: {}", text(&last)), changed, self.metric == metric, p) {
                    self.metric = metric;
                }
            }
        });
        if is_told {
            ui.label(RichText::new(format!("Стрелка: последние {LAST} матчей против остальных {}. Зелёная значит лучше.", before.games)).size(12.0).color(p.text_tertiary));
        }
    }
    /// Every match a point, the mean of the last ten a line. A press opens the match.
    fn chart(&mut self, ui: &mut egui::Ui, games: &[Game], p: &Palette, acts: &mut Vec<Do>) {
        ui.horizontal(|ui| {
            title(ui, "От матча к матчу", p);
            egui::ComboBox::from_id_salt("profile metric").width(220.0).selected_text(self.metric.title()).show_ui(ui, |ui| {
                for metric in Metric::ALL {
                    ui.selectable_value(&mut self.metric, metric, metric.title());
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sign = |ui: &mut egui::Ui, text: &str, draw: &dyn Fn(&egui::Painter, Pos2)| {
                    ui.label(RichText::new(text).size(12.0).color(p.text_secondary));
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 12.0), Sense::hover());
                    draw(ui.painter(), rect.center());
                };
                sign(ui, &format!("среднее за {LAST}"), &|painter, at| _ = painter.line_segment([at - Vec2::new(8.0, 0.0), at + Vec2::new(8.0, 0.0)], Stroke::new(2.0, p.accent)));
                sign(ui, "поражение", &|painter, at| _ = painter.circle(at, 4.0, p.layer, Stroke::new(1.5, p.text_secondary)));
                sign(ui, "победа", &|painter, at| _ = painter.circle_filled(at, 4.5, p.text_secondary));
            });
        });
        let metric = self.metric;
        let points: Vec<(&Game, f64)> = games.iter().rev().filter_map(|game| Some((game, game.value(metric)?))).collect();
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 210.0), Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect(rect, 8.0, p.layer, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
        if points.len() < 2 {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Для графика нужно хотя бы два матча с этими числами", FontId::proportional(13.0), p.text_secondary);
            return;
        }
        let top = nice(points.iter().map(|one| one.1).fold(0.0, f64::max));
        let plot = Rect::from_min_max(rect.min + Vec2::new(62.0, 16.0), rect.max - Vec2::new(20.0, 28.0));
        let x = |k: usize| plot.left() + plot.width() * k as f32 / (points.len() - 1) as f32;
        let y = |value: f64| plot.bottom() - plot.height() * (value / top) as f32;
        for k in 0..=4 {
            let value = top * f64::from(k) / 4.0;
            painter.hline(plot.x_range(), y(value), Stroke::new(1.0, if k == 0 { p.stroke_strong } else { p.stroke }));
            painter.text(Pos2::new(plot.left() - 10.0, y(value)), Align2::RIGHT_CENTER, metric.text(value), FontId::proportional(11.5), p.text_tertiary);
        }
        let every = (points.len() as f32 / (plot.width() / 90.0)).ceil().max(1.0) as usize;
        for k in (0..points.len()).step_by(every).filter(|k| x(*k) < plot.right() - 30.0 || *k == 0) {
            painter.text(Pos2::new(x(k), plot.bottom() + 8.0), Align2::CENTER_TOP, base::short_date(points[k].0.card.time_utc), FontId::proportional(11.0), p.text_tertiary);
        }
        // the line begins where there are enough matches for a mean
        let first = LAST.min(points.len() / 2).max(1);
        let run: Vec<Pos2> = (first - 1..points.len()).filter_map(|k| {
            let window = &points[(k + 1).saturating_sub(LAST)..=k];
            Some(Pos2::new(x(k), y(mean(window.iter().map(|one| one.1))?)))
        }).collect();
        painter.add(egui::Shape::line(run, Stroke::new(2.0, p.accent)));
        let near = response.hover_pos().map(|at| (((at.x - plot.left()) / plot.width() * (points.len() - 1) as f32).round().max(0.0) as usize).min(points.len() - 1));
        let radius = if points.len() > 120 { 2.5 } else { 4.0 };
        for (k, (game, value)) in points.iter().enumerate() {
            let (at, big) = (Pos2::new(x(k), y(*value)), if near == Some(k) { 2.0 } else { 0.0 });
            let color = if near == Some(k) { p.text } else { p.text_secondary };
            if game.won() == Some(true) {
                painter.circle(at, radius + big + 0.5, color, Stroke::new(1.0, p.layer));
            } else {
                painter.circle(at, radius + big, p.layer, Stroke::new(1.5, color));
            }
        }
        let Some(k) = near else { return };
        let (game, value) = points[k];
        painter.vline(x(k), plot.y_range(), Stroke::new(1.0, p.stroke_strong));
        let outcome = match game.won() { Some(true) => "победа", Some(false) => "поражение", None => "итог неизвестен" };
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui_at_pointer(|ui| {
            ui.label(kit::semibold(format!("{}: {}", metric.title(), metric.text(value)), 13.5).color(p.text));
            ui.label(RichText::new(format!("{}, {}", hero_name(game.player()), game.card.map)).size(12.5).color(p.text_secondary));
            ui.label(RichText::new(format!("{}, {outcome}", base::date(game.card.time_utc))).size(12.5).color(p.text_secondary));
        }).clicked().then(|| acts.push(Do::Open(game.key)));
    }

    // ---- what the engine has found in his matches
    /// One report a picture: each is a file of a third of a megabyte.
    fn look_deeper(&mut self, ui: &egui::Ui, teams: &Teams, games: &[Game], base: &base::Base, acts: &mut Vec<Do>) {
        let mut asked = teams.fetches.iter().filter(|(_, _, what)| *what == What::Report).count();
        for game in games.iter().take(DEEP) {
            if self.digests.contains_key(&game.key) {
                continue;
            }
            let file = run::report_of(&teams.report_name(&game.key, &game.card));
            if file.is_file() {
                let read: Option<replay_analytics::report::Report> = std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
                self.digests.insert(game.key, read.and_then(|report| Digest::of(&report, game.player())));
                ui.ctx().request_repaint();
                return;
            }
            let is_there = base.rows.get(&game.key).is_some_and(|row| row.about.report > 0);
            if is_there && asked < AT_ONCE && teams.state == State::Here && !teams.page_broken(&game.key) && !teams.fetches.iter().any(|(_, key, what)| *key == game.key && *what == What::Report) {
                acts.push(Do::Fetch(game.key, What::Report));
                asked += 1;
            }
        }
    }
    fn deep(&mut self, ui: &mut egui::Ui, app: &NativeApp, teams: &Teams, games: &[Game], p: &Palette, acts: &mut Vec<Do>) {
        let seen: Vec<(&Game, &Digest)> = games.iter().take(DEEP).filter_map(|game| Some((game, self.digests.get(&game.key)?.as_ref()?))).collect();
        let bare: Vec<&Game> = games.iter().take(DEEP).filter(|game| {
            let is_there = teams.bases.values().any(|base| base.rows.get(&game.key).is_some_and(|row| row.about.report > 0));
            !is_there && !self.digests.contains_key(&game.key) && crate::replay_passport::plays(game.card.build)
        }).collect();
        ui.horizontal(|ui| {
            title(ui, "Что видно из разборов", p);
            let text = if seen.is_empty() { "ни один из последних матчей ещё не разобран".to_owned() } else { format!("по {} из последних {}", seen.len(), games.len().min(DEEP)) };
            ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let waits = bare.iter().filter(|game| !matches!(app.analysis.progress(&teams.report_name(&game.key, &game.card)), crate::analysis::Progress::None | crate::analysis::Progress::Failed(_))).count();
                if waits > 0 {
                    ui.label(RichText::new(format!("Разбираю в фоне, осталось {waits}")).size(12.5).color(p.text_secondary));
                    ui.spinner();
                } else if !bare.is_empty() {
                    let many = bare.len().min(5);
                    let label = if many == 1 { "Разобрать последний".to_owned() } else { format!("Разобрать последние {many}") };
                    if kit::button(ui, Some(icons::CHART_LINE_UP), &label, false).on_hover_text("Движок переиграет эти матчи в фоне, по нескольку минут на каждый. Разборы увидит вся команда.").clicked() {
                        acts.extend(bare.iter().take(many).map(|game| Do::With(game.key, Then::Analyze)));
                    }
                }
            });
        });
        if seen.is_empty() {
            return;
        }
        let digests: Vec<&Digest> = seen.iter().map(|one| one.1).collect();
        let least = (digests.len() / 2).max(1);
        let all: Vec<Over> = over(&digests).into_iter().filter(|one| one.matches >= least).collect();
        const SHOWN: usize = 4;
        ui.columns(2, |columns| {
            let strong: Vec<&Over> = all.iter().filter(|one| one.one.among >= 0.6).take(SHOWN).collect();
            let weak: Vec<&Over> = all.iter().rev().filter(|one| one.one.among <= 0.4).take(SHOWN).collect();
            measures(&mut columns[0], "Сильные стороны", icons::TREND_UP, p.success, &strong, p);
            measures(&mut columns[1], "Над чем работать", icons::TREND_DOWN, p.warning, &weak, p);
        });
        let mut mistakes: Vec<(&Game, &super::numbers::Mistake)> = seen.iter().flat_map(|(game, digest)| digest.mistakes.iter().map(move |one| (*game, one))).collect();
        mistakes.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight));
        if mistakes.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.label(kit::semibold("Самые дорогие ошибки", 14.5).color(p.text));
        for (game, mistake) in mistakes.into_iter().take(5) {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
            let painter = ui.painter();
            painter.rect(rect, 6.0, if response.hovered() { p.layer_raised } else { p.layer }, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
            let words = |high: f32, right: f32| Rect::from_min_max(rect.min + Vec2::new(16.0, high), Pos2::new(rect.right() - right, rect.top() + high + 18.0));
            line(painter, words(5.0, 330.0), &mistake.title, FontId::new(13.5, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
            line(painter, words(23.0, 330.0), &mistake.detail, FontId::proportional(12.0), p.text_secondary, Align2::LEFT_CENTER);
            let right = |high: f32| Rect::from_min_max(Pos2::new(rect.right() - 320.0, rect.top() + high), Pos2::new(rect.right() - 16.0, rect.top() + high + 18.0));
            line(painter, right(5.0), &format!("−{:.0} % к шансу на победу", mistake.weight), FontId::proportional(13.0), p.warning, Align2::RIGHT_CENTER);
            line(painter, right(23.0), &format!("{}, {}, {}", mistake.clock, game.card.map, base::short_date(game.card.time_utc)), FontId::proportional(12.0), p.text_secondary, Align2::RIGHT_CENTER);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Открыть разбор этого матча").clicked() {
                acts.push(Do::With(game.key, Then::Report));
            }
        }
    }

    fn heroes(&mut self, ui: &mut egui::Ui, app: &mut NativeApp, page: &mut Page, games: &[Game], p: &Palette) {
        title(ui, "Герои", p);
        for (key, games) in split(games, hero_key).into_iter().take(10) {
            let sum = Sum::of(games.iter());
            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
            let painter = ui.painter();
            painter.rect(rect, 6.0, if response.hovered() { p.layer_raised } else { p.layer }, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
            let player = games[0].player();
            page.heads.look(ui.ctx(), app, player.unit.as_deref(), &player.hero);
            page.heads.round(painter, player.unit.as_deref(), &player.hero, Pos2::new(rect.left() + 26.0, rect.center().y), 15.0, p.stroke_strong);
            let damage = sum.means.get(&Metric::Damage).map_or(String::new(), |value| format!("{} ур./мин", Metric::Damage.text(*value)));
            counted(ui, rect, 52.0, &hero_name(player), &sum, &damage, p);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Только матчи на этом герое").clicked() {
                self.hero = if self.hero.as_ref() == Some(&key) { None } else { Some(key) };
            }
        }
    }
}
fn title(ui: &mut egui::Ui, text: &str, p: &Palette) {
    ui.label(kit::semibold(text, 16.0).color(p.text));
}
fn maps(ui: &mut egui::Ui, games: &[Game], p: &Palette) {
    title(ui, "Карты", p);
    for (_, games) in split(games, |game| game.card.map_id.clone().unwrap_or_else(|| game.card.map.clone())).into_iter().take(10) {
        let sum = Sum::of(games.iter());
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
        ui.painter().rect(rect, 6.0, p.layer, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
        counted(ui, rect, 16.0, &games[0].card.map, &sum, "", p);
    }
}
/// A hero or a map: its name, how many matches, the share of those won with a bar, the rest at the right.
fn counted(ui: &egui::Ui, rect: Rect, left: f32, name: &str, sum: &Sum, more: &str, p: &Palette) {
    let painter = ui.painter();
    let part = |from: f32, to: f32| Rect::from_min_max(Pos2::new(rect.left() + from, rect.top()), Pos2::new(rect.left() + to, rect.bottom()));
    let wide = rect.width();
    line(painter, part(left, wide * 0.42), name, FontId::proportional(13.5), p.text, Align2::LEFT_CENTER);
    line(painter, part(wide * 0.43, wide * 0.57), &format!("{} {}", sum.games, matches_word(sum.games)), FontId::proportional(12.5), p.text_secondary, Align2::LEFT_CENTER);
    let text = sum.share().map_or("–".to_owned(), |share| format!("{share:.0} %"));
    line(painter, part(wide * 0.57, wide * 0.65), &text, FontId::new(13.0, crate::theme::semibold()), p.text, Align2::RIGHT_CENTER);
    let bar = Rect::from_min_size(Pos2::new(rect.left() + wide * 0.67, rect.center().y - 2.5), Vec2::new(wide * 0.11, 5.0));
    painter.rect_filled(bar, 2.5, p.control_hover);
    if let Some(share) = sum.share() {
        painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * share as f32 / 100.0, bar.height())), 2.5, p.accent);
    }
    let kda = sum.means.get(&Metric::Kda).map_or(String::new(), |value| format!("КДА {}", Metric::Kda.text(*value)));
    let more = if more.is_empty() { kda } else { more.to_owned() };
    line(painter, part(wide * 0.79, wide - 12.0), &more, FontId::proportional(12.5), p.text_secondary, Align2::RIGHT_CENTER);
}
/// `changed`: the words, whether it is better so, and whether it is worth a colour. True: it was pressed.
#[allow(clippy::too_many_arguments)]
fn tile(ui: &mut egui::Ui, wide: f32, name: &str, value: &str, about: &str, changed: Option<(String, bool, bool)>, chosen: bool, p: &Palette) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, 88.0), Sense::click());
    let painter = ui.painter();
    painter.rect(rect, 8.0, p.layer, Stroke::new(1.0, if chosen { p.accent } else { p.stroke }), StrokeKind::Inside);
    let row = |high: f32, tall: f32| Rect::from_min_max(rect.min + Vec2::new(14.0, high), Pos2::new(rect.right() - 10.0, rect.top() + high + tall));
    line(painter, row(9.0, 18.0), name, FontId::proportional(12.0), p.text_secondary, Align2::LEFT_CENTER);
    let shown = line(painter, row(28.0, 30.0), value, FontId::new(22.0, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
    if let Some((text, better, counts)) = changed {
        // the arrow says where the number went, the colour whether that is good
        let icon = if !counts { icons::EQUALS } else if text.starts_with('+') { icons::ARROW_UP_RIGHT } else { icons::ARROW_DOWN_RIGHT };
        let color = if !counts { p.text_tertiary } else if better { p.success } else { p.danger };
        let place = Rect::from_min_max(Pos2::new(shown.right() + 8.0, shown.top()), Pos2::new(rect.right() - 6.0, shown.bottom()));
        line(painter, place, &format!("{icon} {text}"), FontId::proportional(12.0), color, Align2::LEFT_CENTER);
    }
    line(painter, row(61.0, 18.0), about, FontId::proportional(11.5), p.text_tertiary, Align2::LEFT_CENTER);
    response.clicked()
}
fn measures(ui: &mut egui::Ui, name: &str, icon: &str, color: Color32, all: &[&Over], p: &Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(icon).size(16.0).color(color));
        ui.label(kit::semibold(name, 14.5).color(p.text));
    });
    if all.is_empty() {
        ui.label(RichText::new("Ничего заметно выше или ниже остальных в матче").size(12.5).color(p.text_secondary));
    }
    for over in all {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
        let painter = ui.painter();
        painter.rect(rect, 6.0, p.layer, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
        let one = &over.one;
        line(painter, Rect::from_min_max(rect.min + Vec2::new(14.0, 0.0), Pos2::new(rect.left() + rect.width() * 0.55, rect.bottom())), &one.title, FontId::proportional(13.5), p.text, Align2::LEFT_CENTER);
        line(painter, Rect::from_min_max(Pos2::new(rect.left() + rect.width() * 0.55, rect.top()), Pos2::new(rect.left() + rect.width() * 0.72, rect.bottom())), &unit_text(one.unit, one.value), FontId::new(13.0, crate::theme::semibold()), p.text, Align2::RIGHT_CENTER);
        line(painter, Rect::from_min_max(Pos2::new(rect.left() + rect.width() * 0.73, rect.top()), rect.max - Vec2::new(12.0, 0.0)), &format!("лучше {:.0} %", one.among * 100.0), FontId::proportional(12.5), p.text_secondary, Align2::RIGHT_CENTER);
        response.on_hover_ui(|ui| {
            ui.set_max_width(360.0);
            ui.label(RichText::new(&one.about).size(12.5).color(p.text));
            ui.label(RichText::new(format!("В среднем лучше {:.0} % остальных игроков матча, матчей: {}", one.among * 100.0, over.matches)).size(12.5).color(p.text_secondary));
        });
    }
}
#[allow(clippy::too_many_arguments)]
fn recent(ui: &mut egui::Ui, app: &mut NativeApp, page: &mut Page, teams: &Teams, team: &Team, games: &[Game], p: &Palette, acts: &mut Vec<Do>) {
    let id = ui.id().with("all of his matches");
    let whole = kit::flag(ui.ctx(), id);
    let Some(base) = teams.bases.get(&team.id) else { return };
    for game in games.iter().take(if whole { games.len() } else { 10 }) {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        painter.rect(rect, 6.0, if response.hovered() { p.layer_raised } else { p.layer }, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
        let (word, color) = match game.won() {
            Some(true) => ("Победа", p.success),
            Some(false) => ("Поражение", p.danger),
            None => ("–", p.text_tertiary),
        };
        painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 8.0), Vec2::new(4.0, rect.height() - 16.0)), 2.0, color);
        let player = game.player();
        page.heads.look(ui.ctx(), app, player.unit.as_deref(), &player.hero);
        page.heads.round(painter, player.unit.as_deref(), &player.hero, Pos2::new(rect.left() + 32.0, rect.center().y), 15.0, if player.side == 0 { p.team_blue } else { p.team_red });
        let part = |from: f32, to: f32| Rect::from_min_max(Pos2::new(rect.left() + from, rect.top()), Pos2::new(rect.left() + to, rect.bottom()));
        let font = || FontId::proportional(13.0);
        line(painter, part(58.0, 200.0), &hero_name(player), FontId::new(13.5, crate::theme::semibold()), p.text, Align2::LEFT_CENTER);
        line(painter, part(210.0, 410.0), &game.card.map, font(), p.text, Align2::LEFT_CENTER);
        line(painter, part(420.0, 510.0), word, FontId::new(13.0, crate::theme::semibold()), color, Align2::LEFT_CENTER);
        line(painter, part(520.0, 620.0), &fight(player), font(), p.text, Align2::LEFT_CENTER);
        let damage = game.value(Metric::Damage).map_or(String::new(), |value| format!("{} ур./мин", Metric::Damage.text(value)));
        line(painter, part(630.0, 760.0), &damage, font(), p.text_secondary, Align2::LEFT_CENTER);
        line(painter, part(770.0, rect.width() - 44.0), &format!("{}, {}", base::date(game.card.time_utc), base::mode_name(game.card.mode)), font(), p.text_secondary, Align2::RIGHT_CENTER);
        if base.rows.get(&game.key).is_some_and(|row| row.about.report > 0) || teams.has_report(&game.key, &game.card) {
            painter.text(Pos2::new(rect.right() - 22.0, rect.center().y), Align2::CENTER_CENTER, icons::CHART_LINE_UP, FontId::proportional(15.0), p.text_tertiary);
        }
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            acts.push(Do::Open(game.key));
        }
    }
    if games.len() > 10 && kit::button(ui, None, &if whole { "Свернуть".to_owned() } else { format!("Показать все {}", games.len()) }, false).clicked() {
        kit::set_flag(ui.ctx(), id, !whole);
    }
    ui.add_space(16.0);
}
/// The top of an axis from zero: a round number of which a quarter is round too.
fn nice(most: f64) -> f64 {
    if most <= 0.0 {
        return 1.0;
    }
    let power = 10f64.powf(most.log10().floor());
    [1.0, 2.0, 4.0, 6.0, 8.0, 10.0].into_iter().map(|step| step * power).find(|top| *top >= most).unwrap_or(10.0 * power)
}
#[cfg(test)]
mod tests {
    #[test]
    fn the_top_of_an_axis() {
        assert_eq!([0.0, 0.9, 3.0, 11.0, 4100.0].map(super::nice), [1.0, 1.0, 4.0, 20.0, 6000.0]);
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
