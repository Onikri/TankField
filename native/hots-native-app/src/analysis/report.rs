//! One match: what decided it, then its heroes, its numbers, its moments and its map.
use super::{called, charts, length, line, run, side_color, side_name, Faces};
use crate::egui::{self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Vec2};
use crate::theme::{self, Palette};
use crate::ui::kit;
use egui_phosphor::regular as icons;
use replay_analytics::picture::Picture;
use replay_analytics::report::{Better, Metric, Module, Moment, Report, Unit};
use std::path::{Path, PathBuf};

pub(super) const GAP: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Main,
    Heroes,
    Table,
    Moments,
    Presses,
    Camps,
    Map,
}
pub struct Open {
    pub path: PathBuf,
    pub report: Report,
    pub name: String,
    /// What the ultimates were worth, when it was asked for.
    pub prices: Option<Vec<replay_analytics::prices::Priced>>,
    picture: Picture,
    drawn: charts::Drawn,
    pub tab: Tab,
    /// Whose mistakes are shown.
    side: u8,
    /// The moment on the map, by its number in the report.
    chosen: Option<usize>,
    hero: u8,
    every_number: bool,
    part: Module,
    /// Which moments are listed: of a module, of a side.
    of: Option<Module>,
    of_side: u8,
    heat: usize,
    pub(super) camps: super::camps::Camps,
    /// Only for trials: how far down the page is to be shown.
    scroll: Option<f32>,
}
pub enum Said {
    Nothing,
    Back,
    Show { at: u32, place: Option<[f32; 2]>, player: Option<u8> },
    /// The ultimates are to be priced.
    Price,
    /// To the laboratory of fights.
    Lab { at: u32, place: Option<[f32; 2]> },
}

impl Open {
    pub fn read(name: &str, path: &Path) -> Result<Self, String> {
        fn json<T: serde::de::DeserializeOwned>(file: PathBuf) -> Result<T, String> {
            let text = std::fs::read(&file).map_err(|why| format!("Разбор не открылся: {why}"))?;
            serde_json::from_slice(&text).map_err(|_| "Разбор сохранён другой версией программы, посчитайте матч снова".to_owned())
        }
        let mut report: Report = json(run::report_of(name))?;
        let mut picture: Picture = json(run::picture_of(name))?;
        if report.version != replay_analytics::report::VERSION {
            return Err("Разбор сохранён другой версией программы, посчитайте матч снова".to_owned());
        }
        picture.scenes.resize_with(report.moments.len(), Default::default);
        // shares of one, shown as percents
        for series in &mut report.series {
            series.values.iter_mut().for_each(|v| *v *= 100.0);
        }
        let side = if report.winner == 1 { 2 } else { 1 }; // what the side that lost could have done better comes first
        let mut open = Self {
            path: path.to_owned(),
            name: name.to_owned(),
            prices: super::presses::read(name),
            hero: report.players.first().map_or(1, |player| player.place),
            report,
            picture,
            drawn: Default::default(),
            tab: Tab::Main,
            side,
            chosen: None,
            every_number: false,
            part: Module::Macro,
            of: None,
            of_side: 0,
            heat: 0,
            camps: Default::default(),
            scroll: None,
        };
        open.choose_the_worst();
        Ok(open)
    }
    /// The mistakes of a side in the order of time, with their numbers in the report.
    fn mistakes(&self, side: u8) -> Vec<(usize, &Moment)> {
        self.report.moments.iter().enumerate().filter(|(_, moment)| moment.id == "mistake" && moment.team == side).collect()
    }
    fn choose_the_worst(&mut self) {
        self.chosen = self.mistakes(self.side).into_iter().max_by(|a, b| a.1.weight.total_cmp(&b.1.weight)).map(|one| one.0);
    }
    pub(super) fn choose(&mut self, moment: usize) {
        self.chosen = Some(moment);
    }
    pub fn chosen_moment(&self) -> Option<(u32, Option<[f32; 2]>)> {
        self.report.moments.get(self.chosen?).map(|moment| (moment.at, moment.place))
    }
    pub fn told(&self) -> serde_json::Value {
        serde_json::json!({ "tab": format!("{:?}", self.tab), "side": self.side, "chosen": self.chosen, "hero": self.hero, "part": format!("{:?}", self.part), "moments": self.report.moments.len() })
    }
    pub fn automation(&mut self, what: &str, rest: &str) -> Result<(), String> {
        let number = || rest.parse::<usize>().map_err(|why| format!("{rest}: {why}"));
        match what {
            "tab" => {
                self.tab = match rest {
                    "main" => Tab::Main,
                    "heroes" => Tab::Heroes,
                    "table" => Tab::Table,
                    "moments" => Tab::Moments,
                    "presses" => Tab::Presses,
                    "map" => Tab::Map,
                    "camps" => Tab::Camps,
                    _ => return Err(format!("no tab {rest}")),
                }
            }
            "hero" => self.hero = number()? as u8,
            "part" => self.part = *Module::ALL.get(number()?).ok_or("no such part")?,
            "every" => self.every_number = rest != "off",
            "choose" => self.chosen = Some(number()?),
            "camp" => self.camps.chosen = Some(number()?),
            "heat" => self.heat = number()?,
            "scroll" => self.scroll = Some(number()? as f32),
            "side" => {
                self.side = number()? as u8;
                self.choose_the_worst();
            }
            _ => return Err(format!("unknown word {what}")),
        }
        Ok(())
    }
}

pub(super) fn number(v: f64, digits: usize) -> String {
    let text = format!("{:.*}", digits, v.abs());
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), ""), |(whole, rest)| (whole, rest));
    let mut out = String::new();
    for (k, digit) in whole.chars().enumerate() {
        if k > 0 && (whole.len() - k) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(digit);
    }
    if !rest.is_empty() {
        out = format!("{out},{rest}");
    }
    if v < 0.0 && out.chars().any(|c| ('1'..='9').contains(&c)) { format!("−{out}") } else { out }
}
fn told(v: f64, unit: Unit) -> String {
    let short = |v: f64| if v.fract().abs() < 0.05 || v.abs() >= 100.0 { number(v, 0) } else { number(v, 1) };
    match unit {
        Unit::Count | Unit::PerMinute | Unit::Cells => short(v),
        Unit::Percent => format!("{} %", number(v, 0)),
        Unit::Seconds if v.abs() >= 100.0 => format!("{}{}:{:02}", if v < 0.0 { "−" } else { "" }, v.abs() as u32 / 60, v.abs() as u32 % 60),
        Unit::Seconds => format!("{} с", number(v, if v.abs() < 10.0 && v != 0.0 { 1 } else { 0 })),
        Unit::Milliseconds => format!("{} с", number(v / 1000.0, 2)),
        Unit::Points => number(v, 0),
        Unit::Degrees => format!("{}°", number(v, 0)),
    }
}
/// Places in the order from the best; the same value has the same place.
fn standing(metric: &Metric, place: u8) -> Option<(usize, usize)> {
    let own = metric.players.get(usize::from(place) - 1).copied().flatten()?;
    let known: Vec<f64> = metric.players.iter().flatten().copied().collect();
    let better = match metric.better {
        Better::Neither => return None,
        Better::More => known.iter().filter(|v| **v > own).count(),
        Better::Less => known.iter().filter(|v| **v < own).count(),
    };
    (known.len() > 2 && known.iter().any(|v| *v != own)).then_some((better + 1, known.len()))
}
/// How a number is counted, and which way is good.
fn explained(response: Response, metric: &Metric, more: &str) {
    let way = match metric.better {
        Better::More => "Чем больше, тем лучше.",
        Better::Less => "Чем меньше, тем лучше.",
        Better::Neither => "",
    };
    let text = [metric.about.as_str(), way, more].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" ");
    kit::tip(response, &metric.title, None, Some(&text));
}

pub(super) fn card<R>(ui: &mut egui::Ui, p: &Palette, inside: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = Frame::new().fill(p.layer).stroke(Stroke::new(1.0, p.stroke)).corner_radius(8).inner_margin(Margin::symmetric(16, 14));
    frame
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            inside(ui)
        })
        .inner
}
pub(super) fn title(ui: &mut egui::Ui, text: &str, p: &Palette) {
    ui.label(kit::semibold(text, 16.0).color(p.text));
}
pub(super) fn note(ui: &mut egui::Ui, text: impl Into<String>, p: &Palette) {
    ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
}
/// Two columns, each from the top; `left`: the share of the first.
pub(super) fn columns(ui: &mut egui::Ui, left: f32, first: impl FnOnce(&mut egui::Ui), second: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    let wide = ((width - GAP) * left).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.allocate_ui_with_layout(Vec2::new(wide, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(wide);
            first(ui)
        });
        let rest = width - wide - GAP;
        ui.allocate_ui_with_layout(Vec2::new(rest, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(rest);
            second(ui)
        });
    });
}

/// `progress`: how far the prices of its ultimates are, and in words.
pub fn show(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, progress: Option<(f32, String)>) -> Said {
    let mut said = Said::Nothing;
    let width = ui.available_width() - 12.0; // the bar has its own place
    ui.scope(|ui| {
        ui.set_max_width(width);
        head(ui, open, faces, p, &mut said);
    });
    ui.add_space(GAP);
    let tab = open.tab;
    egui::ScrollArea::vertical().id_salt(("analysis-page", tab as u8)).auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(width);
        if let Some(down) = open.scroll.take() {
            ui.scroll_to_rect(Rect::from_min_size(ui.cursor().min + Vec2::new(0.0, down), Vec2::splat(1.0)), Some(Align::Min));
        }
        match tab {
            Tab::Main => main(ui, open, faces, p, &mut said),
            Tab::Heroes => heroes(ui, open, faces, p),
            Tab::Table => table(ui, open, faces, p),
            Tab::Moments => moments(ui, open, faces, p, &mut said),
            Tab::Presses => super::presses::page(ui, open, faces, p, progress, &mut said),
            Tab::Camps => super::camps::page(ui, open, faces, p, &mut said),
            Tab::Map => over_the_map(ui, open, faces, p),
        }
        ui.add_space(GAP);
    });
    said
}

fn head(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, said: &mut Said) {
    ui.add_space(6.0);
    let (_, date) = called(&open.name);
    ui.horizontal(|ui| {
        if kit::icon_button(ui, icons::ARROW_LEFT, false, true, "К списку матчей", None).clicked() {
            *said = Said::Back;
        }
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(kit::semibold(&open.report.map, 22.0).color(p.text));
            let long = length(open.report.end.saturating_sub(open.report.gates));
            ui.label(RichText::new(if date.is_empty() { long } else { format!("{date}  ·  {long}") }).size(12.5).color(p.text_secondary));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for side in [2u8, 1] {
                let mut team: Vec<_> = open.report.players.iter().filter(|player| player.team == side).collect();
                team.reverse();
                for player in team {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                    faces.round(ui.painter(), player.place, rect.center(), 17.0, side_color(p, side));
                    if kit::tip(response, &player.hero, None, Some("Открыть показатели героя")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        (open.hero, open.tab) = (player.place, Tab::Heroes);
                    }
                }
                let (text, color) = match open.report.winner {
                    0 => ("", p.text_tertiary),
                    winner if winner == side => ("победа", p.success),
                    _ => ("поражение", p.danger),
                };
                let (rect, _) = ui.allocate_exact_size(Vec2::new(82.0, 38.0), Sense::hover());
                let rect = rect.with_max_x(rect.right() - 6.0);
                line(ui.painter(), rect.with_max_y(rect.center().y + 1.0), side_name(side), FontId::new(13.5, theme::semibold()), p.text, Align2::RIGHT_CENTER);
                line(ui.painter(), rect.with_min_y(rect.center().y + 1.0), text, FontId::proportional(12.0), color, Align2::RIGHT_CENTER);
                if side == 2 {
                    ui.add_space(14.0);
                }
            }
        });
    });
    ui.add_space(8.0);
    let tabs = [(Tab::Main, "Главное", None), (Tab::Heroes, "Герои", None), (Tab::Table, "Сравнение", None), (Tab::Moments, "Моменты", None), (Tab::Presses, "Ульты", None), (Tab::Camps, "Лагеря", None), (Tab::Map, "Карта", None)];
    kit::segmented(ui, "analysis-tab", &mut open.tab, &tabs);
}

// ---------------------------------------------------------------- the short answer

fn main(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, said: &mut Said) {
    let Open { report, side, chosen, .. } = open;
    let mut mistakes: Vec<(usize, usize, &Moment)> = Vec::new();
    for team in [1, 2] {
        let of_team = report.moments.iter().enumerate().filter(|(_, moment)| moment.id == "mistake" && moment.team == team);
        mistakes.extend(of_team.enumerate().map(|(number, (index, moment))| (number + 1, index, moment)));
    }
    if let Some(series) = report.series.iter().find(|series| series.id == "win_chance") {
        card(ui, p, |ui| {
            ui.horizontal(|ui| {
                title(ui, "Шанс на победу", p);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let share = report.settings.get("win_model_right_share").copied().unwrap_or(0.0) * 100.0;
                    let of = report.settings.get("win_model_matches").copied().unwrap_or(0.0);
                    let (_, hint) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    ui.painter().text(hint.rect.center(), Align2::CENTER_CENTER, icons::INFO, FontId::proportional(16.0), p.text_tertiary);
                    kit::tip(hint, "Откуда шанс", None, Some(&format!("Считается по талантам, опыту, строениям и погибшим. Подобран по {of:.0} вашим матчам, верно называет победителя в {share:.0} % моментов. Цифры в кружках: главные ошибки каждой стороны.")));
                });
            });
            let before = *chosen;
            charts::chance(ui, report, series, &mistakes, chosen, p);
            if *chosen != before {
                *side = chosen.and_then(|index| report.moments.get(index)).map_or(*side, |moment| moment.team);
            }
        });
        ui.add_space(GAP);
    }
    let before = open.side;
    let left = 0.54;
    let parts = open;
    let shown: Vec<(usize, usize, Moment)> = mistakes_of(parts);
    let cell = std::cell::RefCell::new((parts, said));
    columns(
        ui,
        left,
        |ui| {
            let (open, _) = &mut *cell.borrow_mut();
            card(ui, p, |ui| {
                ui.horizontal(|ui| {
                    title(ui, "Главные ошибки", p);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        kit::segmented(ui, "analysis-side", &mut open.side, &[(1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red))]);
                    });
                });
                ui.add_space(2.0);
                if shown.is_empty() {
                    note(ui, "Заметных падений шанса у этой стороны не было.", p);
                }
                for (number, index, moment) in &shown {
                    if mistake(ui, &open.report, *number, moment, open.chosen == Some(*index), p) {
                        open.chosen = Some(*index);
                    }
                }
            });
            ui.add_space(GAP);
            card(ui, p, |ui| {
                title(ui, "Стороны в цифрах", p);
                sides(ui, &open.report, |metric| metric.main, p);
            });
        },
        |ui| {
            let (open, said) = &mut *cell.borrow_mut();
            scene(ui, open, faces, p, said);
        },
    );
    let (open, _) = cell.into_inner();
    if open.side != before && open.chosen.and_then(|index| open.report.moments.get(index)).is_none_or(|moment| moment.team != open.side) {
        open.choose_the_worst();
    }
}
fn mistakes_of(open: &Open) -> Vec<(usize, usize, Moment)> {
    open.mistakes(open.side).into_iter().enumerate().map(|(number, (index, moment))| (number + 1, index, moment.clone())).collect()
}
/// A row that can be chosen: a mark, two lines, something at the right. True: it was pressed.
fn mistake(ui: &mut egui::Ui, report: &Report, number: usize, moment: &Moment, is_chosen: bool, p: &Palette) -> bool {
    row(ui, is_chosen, p, |ui, _| {
        let (mark, _) = ui.allocate_exact_size(Vec2::new(24.0, ui.spacing().interact_size.y), Sense::hover());
        ui.painter().circle_filled(mark.center(), 11.0, side_color(p, moment.team));
        ui.painter().text(mark.center(), Align2::CENTER_CENTER, number, FontId::new(12.5, theme::semibold()), Color32::WHITE);
    }, moment, report, Some(format!("−{:.0} %", moment.weight)))
}
fn row(ui: &mut egui::Ui, is_chosen: bool, p: &Palette, mark: impl FnOnce(&mut egui::Ui, &Moment), moment: &Moment, report: &Report, right: Option<String>) -> bool {
    let id = ui.next_auto_id();
    let frame = Frame::new().corner_radius(6).inner_margin(Margin::symmetric(10, 8));
    let place = ui.painter().add(egui::Shape::Noop);
    let inside = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            mark(ui, moment);
            let width = ui.available_width();
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(report.clock(moment.at)).size(13.5).color(p.text_secondary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(right) = right {
                            ui.label(kit::semibold(right, 14.0).color(p.text)).on_hover_text("Насколько упал шанс этой стороны на победу");
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(kit::semibold(&moment.title, 14.0).color(p.text)).truncate().selectable(false));
                        });
                    });
                });
                ui.add(egui::Label::new(RichText::new(&moment.detail).size(12.5).color(p.text_secondary)).wrap().selectable(false));
            });
        });
    });
    let rect = inside.response.rect;
    let response = ui.interact(rect, id.with("row"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if is_chosen || response.hovered() {
        let (fill, line) = if is_chosen { (p.accent_soft.gamma_multiply(0.55), p.accent) } else { (p.control_hover, Color32::TRANSPARENT) };
        ui.painter().set(place, egui::epaint::RectShape::new(rect, 6.0, fill, Stroke::new(1.0, line), StrokeKind::Inside));
    }
    response.clicked()
}
/// Values of the two sides beside each other.
pub(super) fn sides(ui: &mut egui::Ui, report: &Report, wanted: impl Fn(&Metric) -> bool, p: &Palette) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
        for (side, align, at) in [(1, Align2::LEFT_CENTER, rect.left_center()), (2, Align2::RIGHT_CENTER, rect.right_center())] {
            let turned = if side == 1 { 1.0 } else { -1.0 };
            ui.painter().circle_filled(at + Vec2::new(5.0 * turned, 0.0), 4.0, side_color(p, side));
            ui.painter().text(at + Vec2::new(14.0 * turned, 0.0), align, side_name(side), FontId::proportional(12.5), p.text_secondary);
        }
    });
    for metric in report.metrics.iter().filter(|metric| metric.teams.iter().any(Option::is_some) && wanted(metric)) {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
        let of = |k: usize| metric.teams.get(k).copied().flatten();
        let is_better = |own: Option<f64>, other: Option<f64>| match (own, other, metric.better) {
            (Some(own), Some(other), Better::More) => own > other,
            (Some(own), Some(other), Better::Less) => own < other,
            _ => false,
        };
        if response.hovered() {
            ui.painter().rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), 5.0, p.control);
        }
        for (own, other, align) in [(of(0), of(1), Align2::LEFT_CENTER), (of(1), of(0), Align2::RIGHT_CENTER)] {
            let (font, color) = if is_better(own, other) { (FontId::new(14.0, theme::semibold()), p.text) } else { (FontId::proportional(14.0), p.text_secondary) };
            let value = if metric.id=="objective_average" {
                own.map_or_else(|| "—".to_owned(), |v| if v<100. {format!("{v:.1}").replace('.',",")} else {told(v,metric.unit)})
            } else {own.map_or_else(||"нет данных".to_owned(), |v| told(v,metric.unit))};
            line(ui.painter(), rect, &value, font, color, align);
        }
        line(ui.painter(), rect.shrink2(Vec2::new(90.0, 0.0)), &metric.title, FontId::proportional(13.0), p.text_secondary, Align2::CENTER_CENTER);
        explained(response, metric, "Лучшее значение выделено.");
        if metric.id=="space" {
            note(ui,"Средняя доля карты, куда команда успевает первой. Например, 51 % означает небольшое преимущество по времени подхода. Подробности во вкладке «Карта».",p);
        }
        if metric.id=="objective_average" {
            if let (Some(a),Some(b))=(of(0),of(1)) {
                let (name,high,low)=if a>b{("Синие",a,b)}else{("Красные",b,a)};
                if low>0. && high>low {
                    note(ui,&format!("{} в среднем на {:.1} % эффективнее",name,(high-low)*100./low).replace('.',","),p);
                }
            }
        }
        if metric.id == "merc_damage" {
            if let Some(words) = replay_analytics::camps::verdict(report) {
                note(ui, words, p);
            }
        }
        if metric.id=="objective_buildings" {
            if let (Some(a),Some(b))=(of(0),of(1)){
                let (name,high,low)=if a>b{("Синие",a,b)}else{("Красные",b,a)};
                let how=if a==b{"Урон сторон одинаков".to_owned()}else if low==0.{format!("Только {} нанесли урон",name.to_lowercase())}else{format!("{name} нанесли на {:.1} % больше",(high-low)*100./low)};
                note(ui,&how,p);
            }
        }
    }
}

/// The chosen moment on the map, and the ways into the replay.
pub(super) fn scene(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, said: &mut Said) {
    card(ui, p, |ui| {
        let Some((moment, scene)) = open.chosen.and_then(|index| Some((open.report.moments.get(index)?, open.picture.scenes.get(index)?))) else {
            title(ui, "Момент на карте", p);
            note(ui, "Выберите момент слева.", p);
            return;
        };
        ui.add(egui::Label::new(kit::semibold(format!("{}  {}", open.report.clock(moment.at), moment.title), 16.0).color(p.text)).truncate());
        let most = Vec2::new(ui.available_width(), 430.0);
        let enemy = match moment.team {
            1 => 2,
            2 => 1,
            _ => 0,
        };
        let on = charts::OnMap { scene: Some(scene), heat: None, marked: &moment.players, zones_of: enemy, place: moment.place, at: scene.at };
        charts::map(ui, &mut open.drawn, &open.picture, &open.report, faces, &on, most, p);
        let before = (moment.at.saturating_sub(scene.at)) / 16;
        let when = if before > 0 { format!("За {before} с до смерти. ") } else { String::new() };
        let circles = if enemy > 0 { "Круги: докуда достают готовые способности врага. " } else { "" };
        note(ui, format!("{when}{circles}Линии: путь за 6 секунд."), p);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let watch = kit::button(ui, Some(icons::PLAY), "Показать в реплее", true);
            if kit::tip(watch, "Показать в реплее", None, Some("Реплей откроется за 10 секунд до момента. Далёкий момент движок доматывает не сразу.")).clicked() {
                *said = Said::Show { at: moment.at, place: moment.place, player: None };
            }
            let lab = kit::button(ui, Some(icons::FLASK), "В лабораторию", false);
            if kit::tip(lab, "В лабораторию", None, Some("Реплей откроется за 5 секунд до момента. Оттуда бой переносится на арену одной кнопкой.")).clicked() {
                *said = Said::Lab { at: moment.at, place: moment.place };
            }
            let play = kit::button(ui, Some(icons::GAME_CONTROLLER), "Сыграть отсюда", false);
            let play = kit::tip(play, "Сыграть отсюда", None, Some("За 10 секунд до момента управление героем переходит к вам."));
            egui::Popup::menu(&play).width(230.0).show(|ui| {
                kit::menu_heading(ui, "За кого играть");
                let mut players: Vec<_> = open.report.players.iter().collect();
                players.sort_by_key(|player| (!moment.players.contains(&player.place), player.team != moment.team, player.place));
                for player in players {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(210.0), 32.0), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 5.0, p.control_hover);
                    }
                    faces.round(ui.painter(), player.place, rect.left_center() + Vec2::new(20.0, 0.0), 11.0, side_color(p, player.team));
                    ui.painter().text(rect.left_center() + Vec2::new(40.0, 0.0), Align2::LEFT_CENTER, &player.hero, FontId::proportional(13.5), p.text);
                    if response.clicked() {
                        *said = Said::Show { at: moment.at, place: moment.place, player: Some(player.place) };
                    }
                }
            });
        });
    });
}

// ---------------------------------------------------------------- one hero

fn heroes(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette) {
    card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let width = ((ui.available_width() - 9.0 * 4.0 - 16.0) / 10.0).floor();
            for (k, player) in open.report.players.iter().enumerate() {
                if k > 0 && player.team != open.report.players[k - 1].team {
                    ui.add_space(16.0);
                }
                let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 74.0), Sense::click());
                let is_own = open.hero == player.place;
                if is_own || response.hovered() {
                    ui.painter().rect(rect, 6.0, if is_own { p.accent_soft.gamma_multiply(0.55) } else { p.control_hover }, Stroke::new(1.0, if is_own { p.accent } else { Color32::TRANSPARENT }), StrokeKind::Inside);
                }
                faces.round(ui.painter(), player.place, Pos2::new(rect.center().x, rect.top() + 28.0), 20.0, side_color(p, player.team));
                line(ui.painter(), Rect::from_min_max(Pos2::new(rect.left() + 4.0, rect.bottom() - 22.0), rect.max - Vec2::new(4.0, 4.0)), &player.hero, FontId::proportional(12.5), if is_own { p.text } else { p.text_secondary }, Align2::CENTER_CENTER);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open.hero = player.place;
                }
            }
        });
    });
    ui.add_space(GAP);
    let own = usize::from(open.hero).saturating_sub(1);
    let team = open.report.players.iter().find(|player| player.place == open.hero).map_or(0, |player| player.team);
    ui.horizontal(|ui| {
        note(ui, "Большая точка: этот герой, малые: остальные девять. Наведите на строку, чтобы узнать, как считается показатель.", p);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            kit::toggle_switch(ui, &mut open.every_number);
            ui.label(RichText::new("Все показатели").size(13.0).color(p.text));
        });
    });
    ui.add_space(GAP - 6.0);
    let of_module = |module: Module| -> Vec<&Metric> { open.report.metrics.iter().filter(|metric| metric.module == module && (open.every_number || metric.main) && metric.players.get(own).copied().flatten().is_some()).collect() };
    let mut parts: Vec<(Module, Vec<&Metric>)> = Module::ALL.into_iter().map(|module| (module, of_module(module))).filter(|(_, metrics)| !metrics.is_empty()).collect();
    // into the shorter column each time
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut high = [0usize; 2];
    for part in parts.drain(..) {
        let size = part.1.len() + 2;
        if high[0] <= high[1] {
            high[0] += size;
            left.push(part);
        } else {
            high[1] += size;
            right.push(part);
        }
    }
    let one = |ui: &mut egui::Ui, parts: &[(Module, Vec<&Metric>)]| {
        for (module, metrics) in parts {
            card(ui, p, |ui| {
                title(ui, module.title(), p);
                for metric in metrics {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
                    if response.hovered() {
                        ui.painter().rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), 5.0, p.control);
                    }
                    let strip = (rect.width() * 0.28).min(150.0);
                    let value = Rect::from_min_max(Pos2::new(rect.right() - 74.0, rect.top()), rect.max);
                    let dots = Rect::from_min_max(Pos2::new(value.left() - strip - 8.0, rect.top() + 4.0), Pos2::new(value.left() - 8.0, rect.bottom() - 4.0));
                    line(ui.painter(), Rect::from_min_max(rect.min, Pos2::new(dots.left() - 10.0, rect.bottom())), &metric.title, FontId::proportional(13.5), p.text, Align2::LEFT_CENTER);
                    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(dots));
                    charts::among(&mut inner, &metric.players, own, side_color(p, team), dots.width(), p);
                    line(ui.painter(), value, &metric.players[own].map_or(String::new(), |v| told(v, metric.unit)), FontId::new(14.0, theme::semibold()), p.text, Align2::RIGHT_CENTER);
                    let place = standing(metric, open.hero).map_or(String::new(), |(place, of)| format!("Место в матче: {place} из {of}."));
                    explained(response, metric, &place);
                }
            });
            ui.add_space(GAP);
        }
    };
    columns(ui, 0.5, |ui| one(ui, &left), |ui| one(ui, &right));
    let talents: Vec<_> = open.report.talents.iter().filter(|talent| talent.player == open.hero).collect();
    if !talents.is_empty() {
        let hero = open.report.players.iter().find(|player| player.place == open.hero).map_or(String::new(), |player| player.unit.trim_start_matches("Hero").to_owned());
        card(ui, p, |ui| {
            title(ui, "Что дали таланты", p);
            note(ui, "Урон и лечение, которых без таланта не было бы совсем. Усиление обычных умений движок по талантам не разделяет.", p);
            for talent in talents {
                let parts: Vec<String> = [(talent.damage, "урона"), (talent.heal, "лечения")].iter().filter(|(v, _)| *v >= 0.5).map(|(v, what)| format!("{} {what}", number(*v, 0))).collect();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(talent_name(&talent.talent, &hero)).size(13.5).color(p.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(kit::semibold(parts.join(", "), 14.0).color(p.text)));
                });
            }
        });
    }
}

/// The talent as the game calls it. One the program's list does not know yet (a new hero's) keeps the name it has in the game's data.
fn talent_name(id: &str, hero: &str) -> String {
    crate::game_ui_catalog::talent(id).map_or_else(|| in_words(id, hero), |known| known.name.clone())
}
pub(super) fn in_words(id: &str, hero: &str) -> String {
    let mut name = String::new();
    for letter in id.strip_prefix(hero).unwrap_or(id).chars() {
        if letter.is_uppercase() && name.chars().last().is_some_and(char::is_lowercase) {
            name.push(' ');
        }
        name.push(letter);
    }
    name
}

// ---------------------------------------------------------------- all ten side by side

fn table(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette) {
    let parts: Vec<(Module, &str, Option<Color32>)> = Module::ALL.into_iter().filter(|module| open.report.metrics.iter().any(|metric| metric.module == *module)).map(|module| (module, module.title(), None)).collect();
    if !parts.iter().any(|part| part.0 == open.part) {
        open.part = parts.first().map_or(Module::Macro, |part| part.0);
    }
    kit::segmented(ui, "analysis-part", &mut open.part, &parts);
    ui.add_space(GAP - 4.0);
    let report = &open.report;
    let of_players: Vec<&Metric> = report.metrics.iter().filter(|metric| metric.module == open.part && metric.players.iter().any(Option::is_some)).collect();
    if !of_players.is_empty() {
        card(ui, p, |ui| {
            let names = 236.0;
            let width = (ui.available_width() - names) / 10.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::hover());
            let column = |rect: Rect, k: usize| Rect::from_min_size(Pos2::new(rect.left() + names + k as f32 * width, rect.top()), Vec2::new(width, rect.height()));
            for player in &report.players {
                let cell = column(rect, usize::from(player.place) - 1);
                faces.round(ui.painter(), player.place, Pos2::new(cell.center().x, cell.top() + 18.0), 15.0, side_color(p, player.team));
                line(ui.painter(), Rect::from_min_max(Pos2::new(cell.left() + 3.0, cell.bottom() - 18.0), cell.max - Vec2::new(3.0, 0.0)), &player.hero, FontId::proportional(11.5), p.text_secondary, Align2::CENTER_CENTER);
            }
            for metric in &of_players {
                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
                ui.painter().hline(rect.x_range(), rect.top() - 3.0, Stroke::new(1.0, p.stroke));
                if response.hovered() {
                    ui.painter().rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), 5.0, p.control);
                }
                line(ui.painter(), Rect::from_min_size(rect.min, Vec2::new(names - 8.0, rect.height())), &metric.title, FontId::proportional(13.5), p.text, Align2::LEFT_CENTER);
                for (k, v) in metric.players.iter().enumerate() {
                    let cell = column(rect, k);
                    let Some(v) = v else {
                        ui.painter().text(cell.center(), Align2::CENTER_CENTER, "·", FontId::proportional(13.0), p.text_tertiary);
                        continue;
                    };
                    // the first and the last, where that says something
                    let color = standing(metric, k as u8 + 1).and_then(|(place, _)| {
                        let same = metric.players.iter().flatten().filter(|other| *other == v).count();
                        let behind = metric.players.iter().flatten().filter(|other| if metric.better == Better::More { *other < v } else { *other > v }).count();
                        match (place, behind) {
                            (1, _) if same <= 2 => Some(p.success),
                            (_, 0) if same <= 2 => Some(p.danger),
                            _ => None,
                        }
                    });
                    if let Some(color) = color {
                        ui.painter().rect_filled(cell.shrink2(Vec2::new(5.0, 3.0)), 5.0, color.gamma_multiply(0.2));
                    }
                    let font = if color.is_some() { FontId::new(13.5, theme::semibold()) } else { FontId::proportional(13.5) };
                    line(ui.painter(), cell, &told(*v, metric.unit), font, if color.is_some() { p.text } else { p.text_secondary }, Align2::CENTER_CENTER);
                }
                explained(response, metric, "");
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (color, text) in [(p.success, "лучший в матче"), (p.danger, "худший в матче")] {
                    let (mark, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    ui.painter().rect_filled(mark, 3.0, color.gamma_multiply(0.45));
                    ui.label(RichText::new(text).size(12.5).color(p.text_secondary));
                    ui.add_space(8.0);
                }
                note(ui, "Точка: у этого героя измерять было нечего.", p);
            });
        });
        ui.add_space(GAP);
    }
    let part = open.part;
    let has_sides = report.metrics.iter().any(|metric| metric.module == part && metric.teams.iter().any(Option::is_some));
    let missing: Vec<_> = report.missing.iter().filter(|missing| missing.module == part).collect();
    let about_sides = |ui: &mut egui::Ui| {
        card(ui, p, |ui| {
            title(ui, "Стороны", p);
            sides(ui, report, |metric| metric.module == part, p);
        });
    };
    let what_is_missing = |ui: &mut egui::Ui| {
        card(ui, p, |ui| {
            title(ui, "Чего посчитать нельзя", p);
            for missing in &missing {
                ui.add_space(2.0);
                ui.label(kit::semibold(&missing.what, 13.5).color(p.text));
                note(ui, &missing.why, p);
            }
        });
    };
    match (has_sides, missing.is_empty()) {
        (true, false) => columns(ui, 0.5, about_sides, what_is_missing),
        (true, true) => about_sides(ui),
        (false, false) => what_is_missing(ui),
        (false, true) => {}
    }
}

// ---------------------------------------------------------------- all moments

fn moments(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette, said: &mut Said) {
    let mut parts: Vec<(Option<Module>, &str, Option<Color32>)> = vec![(None, "Все", None)];
    let title_of = |module: Module| if module == Module::Verdict { "Главные ошибки" } else { module.title() };
    parts.extend(Module::ALL.into_iter().filter(|module| open.report.moments.iter().any(|moment| moment.module == *module)).map(|module| (Some(module), title_of(module), None)));
    ui.horizontal(|ui| {
        kit::segmented(ui, "analysis-moments", &mut open.of, &parts);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            kit::segmented(ui, "analysis-moments-side", &mut open.of_side, &[(0, "Все", None), (1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red))]);
        });
    });
    ui.add_space(GAP - 4.0);
    let shown: Vec<usize> = open.report.moments.iter().enumerate().filter(|(_, moment)| open.of.is_none_or(|module| moment.module == module) && (open.of_side == 0 || moment.team == 0 || moment.team == open.of_side)).map(|one| one.0).collect();
    let high = (ui.clip_rect().bottom() - ui.cursor().top() - GAP).max(420.0);
    let cell = std::cell::RefCell::new((open, said));
    columns(
        ui,
        0.54,
        |ui| {
            let (open, _) = &mut *cell.borrow_mut();
            card(ui, p, |ui| {
                if shown.is_empty() {
                    note(ui, "Таких моментов в матче не было.", p);
                }
                egui::ScrollArea::vertical().id_salt("analysis-moments-list").max_height(high - 30.0).min_scrolled_height(high - 30.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 10.0);
                    for index in &shown {
                        let moment = &open.report.moments[*index];
                        let right = (moment.id == "mistake").then(|| format!("−{:.0} %", moment.weight));
                        let mark = |ui: &mut egui::Ui, moment: &Moment| {
                            let (mark, _) = ui.allocate_exact_size(Vec2::new(8.0, ui.spacing().interact_size.y), Sense::hover());
                            ui.painter().circle_filled(mark.center(), 4.0, side_color(p, moment.team));
                        };
                        if row(ui, open.chosen == Some(*index), p, mark, moment, &open.report, right) {
                            open.chosen = Some(*index);
                        }
                    }
                });
            });
        },
        |ui| {
            let (open, said) = &mut *cell.borrow_mut();
            scene(ui, open, faces, p, said);
        },
    );
}

// ---------------------------------------------------------------- the map over the match

fn over_the_map(ui: &mut egui::Ui, open: &mut Open, faces: &Faces, p: &Palette) {
    let cell = std::cell::RefCell::new(open);
    let has_heats = !cell.borrow().report.heats.is_empty();
    let curves = |ui: &mut egui::Ui| {
        let open = cell.borrow();
        let report = &open.report;
        if let Some(space) = report.series.iter().find(|series| series.id == "space") {
            card(ui, p, |ui| {
                title(ui, "Контроль карты", p);
                note(ui, "Каждые 0,5 с сравниваем время пути живых героев до каждой проходимой клетки. График показывает долю клеток, до которых синие успевают первыми. Равные результаты исключены. Учитывается скорость верхом, без рывков и телепортации.", p);
                charts::curve(ui, report, space, Some(50.0), 170.0, " %", p);
            });
            ui.add_space(GAP);
        }
        card(ui, p, |ui| {
            title(ui, "Где стоят волны", p);
            note(ui, "0 % у базы синих, 100 % у базы красных.", p);
            for lane in report.series.iter().filter(|series| series.id.starts_with("wave_")) {
                ui.add_space(4.0);
                ui.label(RichText::new(&lane.title).size(13.0).color(p.text));
                charts::curve(ui, report, lane, Some(50.0), 104.0, " %", p);
            }
        });
    };
    if !has_heats {
        return curves(ui);
    }
    columns(
        ui,
        0.42,
        |ui| {
            let open = &mut *cell.borrow_mut();
            card(ui, p, |ui| {
                title(ui, "Обзор перед событием карты", p);
                note(ui, "Что сторона видела за 30 секунд до события. Чем ярче, тем дольше.", p);
                let count = open.report.heats.len();
                open.heat = open.heat.min(count - 1);
                let chosen = &open.report.heats[open.heat];
                let (mut at, mut team) = (chosen.at, chosen.team);
                let mut times: Vec<u32> = open.report.heats.iter().map(|heat| heat.at).collect();
                times.dedup();
                let labels: Vec<String> = times.iter().map(|at| open.report.clock(*at)).collect();
                let options: Vec<(u32, &str, Option<Color32>)> = times.iter().zip(&labels).map(|(at, label)| (*at, label.as_str(), None)).collect();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    kit::segmented(ui, "analysis-heat-side", &mut team, &[(1, "Синие", Some(p.team_blue)), (2, "Красные", Some(p.team_red))]);
                    kit::segmented(ui, "analysis-heat", &mut at, &options);
                });
                if let Some(k) = open.report.heats.iter().position(|heat| heat.at == at && heat.team == team) {
                    open.heat = k;
                }
                let most = Vec2::new(ui.available_width(), 520.0);
                let heat = &open.report.heats[open.heat];
                let on = charts::OnMap { scene: None, heat: Some(heat), marked: &[], zones_of: 0, place: None, at: heat.at };
                charts::map(ui, &mut open.drawn, &open.picture, &open.report, faces, &on, most, p);
            });
        },
        curves,
    );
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
