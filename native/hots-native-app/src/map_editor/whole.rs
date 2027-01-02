//! The ground of the whole map at once (hots-map-project, sculpt.rs): hills out of a map of noise, rain and slides, textures by how steep and how high
//! it is. While the numbers are being chosen the draft shows what comes of them; a thread of its own reckons it, always from what lay there before.
use super::relief_panel::{check, modes, slider};
use super::{Editor, Going};
use crate::egui::{self, ColorImage, RichText, TextureHandle, TextureOptions, Vec2};
use crate::theme::Palette;
use crate::ui::kit;
use egui_phosphor::regular as icons;
use hots_map_project::{layers_of, Bed, Family, Layer, Make, Paint, Relief, Rolling, Sculpt, Weather, ANY, FAMILIES};
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

/// So wide the picture of the noise is, in pixels.
const WIDE: usize = 256;
/// More of them would only cover each other: a block of the map has eight textures.
const MOST_LAYERS: usize = 8;
const LAYERS: [&str; MOST_LAYERS] = ["Слой 1", "Слой 2", "Слой 3", "Слой 4", "Слой 5", "Слой 6", "Слой 7", "Слой 8"];

type Work = (Relief, Paint);
struct Told {
    made: Work,
    picture: ([usize; 2], Vec<u8>),
}
#[derive(Clone, Debug, PartialEq)]
struct Numbers {
    rolling: Rolling,
    is_rolling: bool,
    weather: Weather,
    is_shut: bool,
    /// Degrees.
    steep: f64,
    is_dressed: bool,
    layers: Vec<Layer>,
}
impl Default for Numbers {
    fn default() -> Self {
        Self { rolling: Rolling::default(), is_rolling: false, weather: Weather::default(), is_shut: true, steep: 45.0, is_dressed: false, layers: Vec::new() }
    }
}
impl Numbers {
    fn is_nothing(&self) -> bool {
        !self.is_rolling && self.weather == Weather::default() && !self.is_dressed
    }
    fn sculpt(&self) -> Sculpt {
        let rolling = Rolling { height: if self.is_rolling { self.rolling.height } else { 0.0 }, ..self.rolling };
        Sculpt { rolling, weather: self.weather, layers: if self.is_dressed { self.layers.clone() } else { Vec::new() }, shut: self.is_shut.then(|| self.steep.to_radians().tan()) }
    }
}
/// What lay there before the first number was changed.
struct Begun {
    before: Work,
    bed: Arc<Bed>,
    names: Vec<String>,
    sets: BTreeMap<[i32; 2], usize>,
    /// The numbers the draft shows by now.
    shown: Option<Numbers>,
}
#[derive(Default)]
pub(super) struct Whole {
    /// The panel shows this and not the brushes.
    pub is_open: bool,
    numbers: Numbers,
    /// The ground its layers were chosen for.
    dressed_for: String,
    begun: Option<Begun>,
    busy: Option<(Numbers, Receiver<Told>)>,
    picture: Option<TextureHandle>,
    open: Option<&'static str>,
    /// The layer whose limits are shown.
    layer: Option<usize>,
}
impl Whole {
    pub fn is_down(&self) -> bool {
        self.begun.is_some()
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"open": self.is_open, "begun": self.begun.is_some(), "ready": self.begun.as_ref().is_none_or(|begun| begun.shown.as_ref() == Some(&self.numbers)), "layers": self.numbers.layers.iter().map(|layer| layer.texture.clone()).collect::<Vec<_>>()})
    }
}
const SHAPES: [(Option<Make>, &str, &str, &str, &str); 6] = [
    (None, "even", "Как есть", icons::MINUS, "Рельеф не меняется: можно пустить дождь или раскрасить то, что уже есть"),
    (Some(Make::Hills), "hills", "Холмы", icons::MOUNTAINS, "Мягкие холмы и низины"),
    (Some(Make::Ridges), "ridges", "Хребты", icons::TRIANGLE, "Острые гребни, между ними долины"),
    (Some(Make::Dunes), "dunes", "Дюны", icons::WAVES, "Длинные волны, с одной стороны круче"),
    (Some(Make::Terraces), "terraces", "Террасы", icons::STAIRS, "Ровные ступени одна над другой"),
    (Some(Make::Canyons), "canyons", "Каньоны", icons::PATH, "Равнина, прорезанная извилистыми долинами"),
];

impl Editor {
    /// The textures an open ground of this map would have: of the family that has the most of them in the map's list.
    fn layers_of_the_map(&mut self) -> Vec<Layer> {
        let slots = self.slots();
        let has = |name: &str| slots.iter().any(|slot| slot.name.eq_ignore_ascii_case(name));
        let Some(family) = FAMILIES.iter().max_by_key(|family| family.dress().iter().filter(|layer| has(&layer.texture)).count()) else { return Vec::new() };
        let mut all: Vec<Layer> = Vec::new();
        for mut layer in Family::of(family.key).dress() {
            layer.texture = super::areas::fitted(&slots, family, &layer.texture);
            if !layer.texture.is_empty() && all.iter().all(|other| other.texture != layer.texture) {
                all.push(layer);
            }
        }
        all
    }
    /// From here on the draft follows the numbers.
    fn begin_the_whole(&mut self) -> bool {
        if self.whole.begun.is_some() {
            return true;
        }
        let Some(ground) = self.ground_paint().filter(|_| self.land.is_known() && self.going == Going::Edited) else { return false };
        let [_, _, right, top] = self.land.sides();
        let size = [right + 1, top + 1];
        let below = |x: i32, y: i32| super::relief::below(&self.land, &self.lining, x, y);
        let bed = Arc::new(Bed::new(&self.project, size, &below));
        let blocks = (0..=top / 8).flat_map(|y| (0..=right / 8).map(move |x| [x, y]));
        let sets = blocks.filter_map(|block| Some((block, ground.set(block)?))).collect();
        let names = super::painting::names_in(&ground, self.project.paint());
        self.whole.begun = Some(Begun { before: (self.project.relief().clone(), self.project.paint().clone()), bed, names, sets, shown: None });
        true
    }
    /// Every picture: what was reckoned comes onto the draft, and what was changed since then is asked for.
    pub(super) fn go_on_with_the_whole(&mut self, context: &egui::Context) {
        if let Some((numbers, told)) = &self.whole.busy {
            match told.try_recv() {
                Ok(Told { made, picture: (size, pixels) }) => {
                    let numbers = numbers.clone();
                    self.whole.busy = None;
                    if let Some(begun) = &mut self.whole.begun {
                        begun.shown = Some(numbers);
                        self.whole.picture = Some(context.load_texture("noise of the ground", ColorImage::from_gray(size, &pixels), TextureOptions::LINEAR));
                        self.project.sculpted(made);
                        self.look_at_the_draft();
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.whole.busy = None,
            }
        }
        let numbers = &self.whole.numbers;
        let Some(begun) = self.whole.begun.as_ref().filter(|begun| self.whole.busy.is_none() && begun.shown.as_ref() != Some(numbers)) else { return };
        let (bed, numbers, context) = (begun.bed.clone(), numbers.clone(), context.clone());
        let layers = layers_of(&numbers.layers, &begun.names, &begun.sets);
        let ((tell, told), sculpt) = (mpsc::channel(), numbers.sculpt());
        let rolling = numbers.rolling;
        std::thread::spawn(move || {
            let made = bed.sculpt(&sculpt, &layers);
            let _ = tell.send(Told { made, picture: bed.picture(&rolling, WIDE) });
            context.request_repaint();
        });
        self.whole.busy = Some((numbers, told));
    }
    /// What the draft shows is the map's own now, one step of it.
    pub(super) fn settle_the_whole(&mut self) {
        let Some(begun) = self.whole.begun.take() else { return };
        self.whole.busy = None;
        if self.project.settled(&begun.before, "Земля: вся карта") {
            self.touched();
        }
        // the next one begins from what lies there now: the same rain twice only when it is asked for
        let numbers = &mut self.whole.numbers;
        (numbers.is_rolling, numbers.weather, numbers.is_dressed) = (false, Weather::default(), false);
    }
    /// ... or it has not been.
    fn drop_the_whole(&mut self) {
        let Some(begun) = self.whole.begun.take() else { return };
        self.whole.busy = None;
        self.project.sculpted(begun.before);
        let numbers = &mut self.whole.numbers;
        (numbers.is_rolling, numbers.weather, numbers.is_dressed) = (false, Weather::default(), false);
        self.look_at_the_draft();
    }

    pub(super) fn whole_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        if !self.land.is_known() {
            ui.label(RichText::new("Земля карты ещё читается…").color(p.text_secondary));
            return;
        }
        if self.whole.dressed_for != self.project.ground {
            let layers = self.layers_of_the_map();
            if !layers.is_empty() {
                (self.whole.numbers.layers, self.whole.dressed_for) = (layers, self.project.ground.clone());
            }
        }
        let mut numbers = self.whole.numbers.clone();
        ui.label(kit::semibold("Рельеф", 14.0).color(p.text));
        let mut shape = numbers.is_rolling.then_some(numbers.rolling.make);
        modes(ui, p, &mut shape, &SHAPES);
        numbers.is_rolling = shape.is_some();
        if let Some(make) = shape {
            numbers.rolling.make = make;
            let rolling = &mut numbers.rolling;
            if let Some(picture) = &self.whole.picture {
                let wide = ui.available_width();
                let size = picture.size_vec2();
                let size = size * (wide / size.x).min(150.0 / size.y);
                ui.vertical_centered(|ui| ui.add(egui::Image::new((picture.id(), size)).corner_radius(6))).inner.on_hover_text("Карта шумов: где светлее, там выше");
            }
            if kit::button(ui, Some(icons::SHUFFLE), "Другой рисунок", true).on_hover_text("Те же холмы, но в других местах").clicked() {
                rolling.seed = rolling.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            }
            slider(ui, p, "Высота, кл", &mut rolling.height, 0.5..=6.0, 1);
            slider(ui, p, "Размер, кл", &mut rolling.size, 6.0..=70.0, 0);
            percent(ui, p, "Впадины %", &mut rolling.sunk);
            percent(ui, p, "Мелочи %", &mut rolling.detail);
            percent(ui, p, "Изгибы %", &mut rolling.bend);
        }
        ui.add_space(4.0);
        ui.label(kit::semibold("Эрозия", 14.0).color(p.text));
        percent(ui, p, "Дождь %", &mut numbers.weather.rain);
        percent(ui, p, "Осыпание %", &mut numbers.weather.slides);
        ui.label(RichText::new("Дождь прорезает русла и долины, осыпание кладёт крутое положе").size(12.0).color(p.text_secondary));
        check(ui, &mut numbers.is_shut, "Крутое закрыто для ходьбы");
        if numbers.is_shut {
            slider(ui, p, "Круче, °", &mut numbers.steep, 20.0..=75.0, 0);
        }
        ui.add_space(4.0);
        ui.label(kit::semibold("Текстуры", 14.0).color(p.text));
        check(ui, &mut numbers.is_dressed, "Раскрасить по рельефу");
        if numbers.is_dressed {
            self.layers(ui, p, &mut numbers.layers);
        }
        if numbers != self.whole.numbers {
            // only a number that does something begins it
            if self.whole.begun.is_some() || numbers.is_nothing() || self.begin_the_whole() {
                self.whole.numbers = numbers;
            }
        }
        ui.add_space(4.0);
        if let Some(begun) = &self.whole.begun {
            let is_ready = begun.shown.as_ref() == Some(&self.whole.numbers);
            ui.horizontal(|ui| {
                if kit::button(ui, Some(icons::CHECK), "Применить", true).on_hover_text("Одним шагом, его можно отменить (Ctrl+Z)").clicked() && is_ready {
                    self.settle_the_whole();
                }
                if kit::button(ui, Some(icons::X), "Не надо", false).on_hover_text("Земля останется, какой была").clicked() {
                    self.drop_the_whole();
                }
                if !is_ready {
                    ui.spinner();
                }
            });
        }
        ui.label(RichText::new("Дороги, реки, постройки, лагеря, посёлки и места команд остаются на своей высоте").size(12.0).color(p.text_secondary));
        self.draft_strip(ui, p);
    }
    fn layers(&mut self, ui: &mut egui::Ui, p: &Palette, layers: &mut Vec<Layer>) {
        ui.label(RichText::new("Нижние в списке ложатся поверх верхних, края переходят друг в друга").size(12.0).color(p.text_secondary));
        let slots = self.slots();
        let mut open = self.whole.open;
        let (mut gone, mut up) = (None, None);
        for (k, layer) in layers.iter_mut().enumerate() {
            self.line_texture(ui, p, &slots, LAYERS[k.min(MOST_LAYERS - 1)], &mut layer.texture, &mut open);
            let is_shown = self.whole.layer == Some(k);
            ui.horizontal(|ui| {
                ui.label(RichText::new(told(layer)).size(12.0).color(p.text_secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::icon_button(ui, icons::TRASH, false, true, "Убрать слой", None).clicked() {
                        gone = Some(k);
                    }
                    if kit::icon_button(ui, icons::ARROW_UP, false, k > 0, "Под предыдущий", None).clicked() && k > 0 {
                        up = Some(k);
                    }
                    if kit::icon_button(ui, icons::SLIDERS_HORIZONTAL, is_shown, true, "Где лежит", None).clicked() {
                        self.whole.layer = if is_shown { None } else { Some(k) };
                    }
                });
            });
            if is_shown {
                limits(ui, p, layer);
            }
        }
        self.whole.open = open;
        if let Some(k) = up {
            layers.swap(k, k - 1);
            self.whole.layer = None;
        }
        if let Some(k) = gone {
            layers.remove(k);
            self.whole.layer = None;
        }
        ui.horizontal(|ui| {
            if layers.len() < MOST_LAYERS && kit::button(ui, Some(icons::PLUS), "Слой", false).on_hover_text("Ещё одна текстура поверх остальных").clicked() {
                let free = slots.iter().find(|slot| layers.iter().all(|layer| layer.texture != slot.name));
                layers.push(Layer { texture: free.map_or(String::new(), |slot| slot.name.clone()), share: 0.3, ..Layer::default() });
                self.whole.layer = Some(layers.len() - 1);
            }
            if kit::button(ui, Some(icons::ARROW_COUNTER_CLOCKWISE), "Набор карты", false).on_hover_text("Слои, подобранные под текстуры этой карты").clicked() {
                *layers = self.layers_of_the_map();
                self.whole.layer = None;
            }
        });
    }

    /// `engine editor whole open | hills|ridges|dunes|terraces|canyons|even | height N | size N | sunk N | detail N | bend N | seed N | rain N | slides N |
    /// steep N | dress | apply | drop`
    pub(super) fn whole_told(&mut self, rest: &str) -> Result<(), String> {
        let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
        let number = || more.trim().parse::<f64>().map_err(|_| "a number");
        match word {
            "open" => {
                self.let_go();
                (self.tool, self.whole.is_open) = (super::tools::Tool::Land, true);
                return Ok(());
            }
            "apply" => return Ok(self.settle_the_whole()),
            "drop" => return Ok(self.drop_the_whole()),
            _ => {}
        }
        if !self.begin_the_whole() {
            return Err("the ground is not known yet".into());
        }
        let numbers = &mut self.whole.numbers;
        if let Some(shape) = SHAPES.iter().find(|shape| shape.1 == word) {
            numbers.is_rolling = shape.0.is_some();
            numbers.rolling.make = shape.0.unwrap_or_default();
            return Ok(());
        }
        match word {
            "height" => numbers.rolling.height = number()?,
            "size" => numbers.rolling.size = number()?,
            "sunk" => numbers.rolling.sunk = number()?,
            "detail" => numbers.rolling.detail = number()?,
            "bend" => numbers.rolling.bend = number()?,
            "seed" => numbers.rolling.seed = number()? as u32,
            "rain" => numbers.weather.rain = number()?,
            "slides" => numbers.weather.slides = number()?,
            "steep" => numbers.steep = number()?,
            "dress" => numbers.is_dressed = true,
            _ => return Err("whole what?".into()),
        }
        Ok(())
    }
}
/// Where it lies, in a few words.
fn told(layer: &Layer) -> String {
    let mut all = Vec::new();
    if layer.share < 1.0 { all.push(format!("пятна {:.0}%", layer.share * 100.0)) }
    match layer.steep {
        [from, to] if from > 0.0 && to < 50.0 => all.push("на склонах".to_owned()),
        [from, _] if from > 0.0 => all.push("на крутом".to_owned()),
        [_, to] if to < 50.0 => all.push("на пологом".to_owned()),
        _ => {}
    }
    if layer.high[0] > ANY[0] { all.push("на высоком".to_owned()) }
    if layer.high[1] < ANY[1] { all.push("в низинах".to_owned()) }
    if layer.hollow > 0.0 { all.push("во впадинах".to_owned()) }
    if layer.hollow < 0.0 { all.push("на буграх".to_owned()) }
    if all.is_empty() { "везде".to_owned() } else { all.join(", ") }
}
fn percent(ui: &mut egui::Ui, p: &Palette, label: &str, value: &mut f64) {
    let mut whole = *value * 100.0;
    slider(ui, p, label, &mut whole, 0.0..=100.0, 0);
    // a slider that nobody has touched changes nothing
    if (whole - *value * 100.0).abs() > 1e-6 {
        *value = whole / 100.0;
    }
}
/// The limits of a layer. A limit at the end of its slider is none.
fn limits(ui: &mut egui::Ui, p: &Palette, layer: &mut Layer) {
    egui::Frame::new().fill(kit::with_alpha(p.text, 0.04)).corner_radius(8).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        percent(ui, p, "Пятна %", &mut layer.share);
        if layer.share < 1.0 {
            slider(ui, p, "Размер, кл", &mut layer.size, 2.0..=50.0, 0);
        }
        percent(ui, p, "Мягкость %", &mut layer.soft);
        percent(ui, p, "Плотность %", &mut layer.force);
        let mut limit = |label: &str, value: &mut f64, [least, most]: [f64; 2], none: f64, of: fn(f64) -> f64, back: fn(f64) -> f64| {
            let is_none = (*value - none).abs() < 1e-6;
            let end = if none < 0.0 { least } else { most };
            let was = if is_none { end } else { back(*value).clamp(least, most) };
            let mut is = was;
            slider(ui, p, label, &mut is, least..=most, 0);
            if (is - was).abs() > 1e-6 {
                *value = if (is - end).abs() < 0.5 { none } else { of(is) };
            }
        };
        let (steep, back): (fn(f64) -> f64, fn(f64) -> f64) = (|degrees| degrees.to_radians().tan(), |steep| steep.atan().to_degrees());
        limit("Круче, °", &mut layer.steep[0], [0.0, 80.0], ANY[0], steep, back);
        limit("Положе, °", &mut layer.steep[1], [0.0, 80.0], ANY[1], steep, back);
        limit("Выше", &mut layer.high[0], [-4.0, 12.0], ANY[0], |high| high, |high| high);
        limit("Ниже", &mut layer.high[1], [-4.0, 12.0], ANY[1], |high| high, |high| high);
        slider(ui, p, "Впадины", &mut layer.hollow, -1.0..=1.0, 1);
        ui.label(RichText::new("Обычная земля лежит на высоте 8. Впадины: 1 — только в них, −1 — только на буграх").size(12.0).color(p.text_secondary));
    });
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
