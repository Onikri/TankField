//! Tank Field visual language: Fluent-style layered surfaces (Mica base,
//! layer cards, acrylic overlays above the 3D scene), Segoe UI Variable type
//! ramp and selectable interface palettes.
use eframe::egui::{
    self, epaint::Shadow, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Kept for callers that only need the accent (loading bars, Android).
pub const ACCENT: Color32 = Color32::from_rgb(157, 140, 255);

pub const SEMIBOLD: &str = "tf-semibold";

pub fn semibold() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

/// Colour tokens for one theme. Every UI surface reads from here instead of
/// hard-coding colours, so both themes stay coherent.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Window "Mica" background behind all layers.
    pub base: Color32,
    /// Docked cards (team panels, HUD, settings rows).
    pub layer: Color32,
    /// Hovered / raised elements inside a layer.
    pub layer_raised: Color32,
    /// Floating acrylic over the 3D viewport.
    pub overlay: Color32,
    pub stroke: Color32,
    pub stroke_strong: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub accent: Color32,
    pub accent_fill: Color32,
    /// Accent wash used for selected rows / nav items.
    pub accent_soft: Color32,
    /// Text drawn on a solid accent fill.
    pub on_accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    /// HotS talent gold: unlocked tiers and chosen talents.
    pub gold: Color32,
    pub team_blue: Color32,
    pub team_red: Color32,
    pub viewport: Color32,
    pub shadow: Color32,
}

pub const DARK: Palette = Palette {
    dark: true,
    base: Color32::from_rgb(25, 25, 29),
    layer: Color32::from_rgb(34, 34, 39),
    layer_raised: Color32::from_rgb(43, 43, 50),
    overlay: Color32::from_rgba_premultiplied(31, 31, 36, 236),
    stroke: Color32::from_rgba_premultiplied(17, 17, 17, 17),
    stroke_strong: Color32::from_rgba_premultiplied(34, 34, 34, 34),
    control: Color32::from_rgba_premultiplied(15, 15, 15, 15),
    control_hover: Color32::from_rgba_premultiplied(24, 24, 24, 24),
    control_pressed: Color32::from_rgba_premultiplied(9, 9, 9, 9),
    text: Color32::from_rgb(240, 240, 244),
    text_secondary: Color32::from_rgb(178, 178, 190),
    text_tertiary: Color32::from_rgb(124, 124, 138),
    accent_fill: ACCENT,
    accent: Color32::from_rgb(157, 140, 255),
    accent_soft: Color32::from_rgb(58, 53, 92),
    on_accent: Color32::from_rgb(22, 18, 46),
    success: Color32::from_rgb(108, 203, 138),
    warning: Color32::from_rgb(240, 181, 86),
    danger: Color32::from_rgb(240, 116, 116),
    gold: Color32::from_rgb(232, 192, 100),
    team_blue: Color32::from_rgb(79, 157, 235),
    team_red: Color32::from_rgb(229, 84, 95),
    viewport: Color32::from_rgb(12, 12, 15),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 120),
};

pub const LIGHT: Palette = Palette {
    dark: false,
    base: Color32::from_rgb(236, 237, 241),
    layer: Color32::from_rgb(251, 251, 252),
    layer_raised: Color32::from_rgb(242, 242, 246),
    overlay: Color32::from_rgba_premultiplied(250, 250, 251, 242),
    stroke: Color32::from_rgba_premultiplied(0, 0, 0, 22),
    stroke_strong: Color32::from_rgba_premultiplied(0, 0, 0, 40),
    control: Color32::from_rgba_premultiplied(0, 0, 0, 10),
    control_hover: Color32::from_rgba_premultiplied(0, 0, 0, 18),
    control_pressed: Color32::from_rgba_premultiplied(0, 0, 0, 26),
    text: Color32::from_rgb(26, 26, 32),
    text_secondary: Color32::from_rgb(86, 86, 100),
    text_tertiary: Color32::from_rgb(132, 132, 146),
    accent_fill: Color32::from_rgb(106, 88, 230),
    accent: Color32::from_rgb(106, 88, 230),
    accent_soft: Color32::from_rgb(226, 222, 252),
    on_accent: Color32::WHITE,
    success: Color32::from_rgb(34, 140, 78),
    warning: Color32::from_rgb(178, 112, 14),
    danger: Color32::from_rgb(196, 52, 60),
    gold: Color32::from_rgb(170, 122, 20),
    team_blue: Color32::from_rgb(36, 118, 204),
    team_red: Color32::from_rgb(204, 54, 68),
    viewport: Color32::from_rgb(12, 12, 15),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 46),
};

pub const ECLIPSE: Palette = Palette {
    base: Color32::from_rgb(23, 18, 19),
    layer: Color32::from_rgb(36, 35, 35),
    layer_raised: Color32::from_rgb(61, 56, 55),
    overlay: Color32::from_rgba_premultiplied(32, 29, 29, 246),
    stroke: Color32::from_rgb(66, 57, 57),
    stroke_strong: Color32::from_rgb(101, 83, 82),
    control: Color32::from_rgb(61, 56, 55),
    control_hover: Color32::from_rgb(81, 68, 67),
    control_pressed: Color32::from_rgb(46, 37, 37),
    text: Color32::from_rgb(249, 244, 241),
    text_secondary: Color32::from_rgb(210, 206, 199),
    text_tertiary: Color32::from_rgb(178, 166, 162),
    accent: Color32::from_rgb(255, 139, 126),
    accent_fill: Color32::from_rgb(161, 26, 23),
    accent_soft: Color32::from_rgb(92, 33, 32),
    on_accent: Color32::WHITE,
    viewport: Color32::from_rgb(16, 13, 14),
    ..DARK
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme { Eclipse, Dark, Light }

impl Theme {
    pub fn load() -> Self {
        match std::fs::read_to_string(crate::places::kept().join("theme.txt")).unwrap_or_default().trim() {
            "dark" => Self::Dark,
            "light" => Self::Light,
            _ => Self::Eclipse,
        }
    }

    pub fn save(self) -> std::io::Result<()> {
        let dir = crate::places::kept();
        std::fs::create_dir_all(&dir)?;
        let name = match self { Self::Dark => "dark", Self::Light => "light", Self::Eclipse => "eclipse" };
        std::fs::write(dir.join("theme.txt"), name)
    }

    pub fn next(self) -> Self {
        match self { Self::Eclipse => Self::Dark, Self::Dark => Self::Light, Self::Light => Self::Eclipse }
    }

    pub fn action(self) -> &'static str {
        match self.next() {
            Self::Dark => "Включить тёмную тему",
            Self::Light => "Включить светлую тему",
            Self::Eclipse => "Включить тему «Затмение»",
        }
    }

    pub fn palette(self) -> Palette {
        match self { Self::Eclipse => ECLIPSE, Self::Dark => DARK, Self::Light => LIGHT }
    }
}

pub fn current(ctx: &egui::Context) -> Palette {
    ctx.data(|d| d.get_temp::<Theme>(egui::Id::new("tf-theme"))).unwrap_or(Theme::Eclipse).palette()
}

fn read_system_font(name: &str) -> Option<Vec<u8>> {
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
        std::fs::read(root.join("Fonts").join(name)).ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = name;
        None
    }
}

/// Players' nicks come in any script. The system's own fonts for these are tens of megabytes, so each is taken only when a letter of it turns up.
const SCRIPTS: [(&str, fn(char) -> bool); 3] = [
    ("malgun.ttf", |c| matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7af}')),
    ("msyh.ttc", |c| matches!(c, '\u{2e80}'..='\u{312f}' | '\u{3190}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')),
    ("LeelawUI.ttf", |c| matches!(c, '\u{0e00}'..='\u{0eff}')),
];
static ASKED: AtomicU8 = AtomicU8::new(0);
static HAS_COME: AtomicBool = AtomicBool::new(false);
static MORE: Mutex<Vec<(&str, Arc<FontData>)>> = Mutex::new(Vec::new());
/// This text is going to be shown: the fonts it needs are read, away from the window.
pub fn letters_of(text: &str) {
    for (k, (file, has)) in SCRIPTS.iter().enumerate() {
        if text.chars().any(has) && ASKED.fetch_or(1 << k, Relaxed) & 1 << k == 0 {
            std::thread::spawn(move || {
                if let Some(bytes) = read_system_font(file) {
                    MORE.lock().unwrap_or_else(|e| e.into_inner()).push((file, Arc::new(FontData::from_owned(bytes))));
                    HAS_COME.store(true, Relaxed);
                }
            });
        }
    }
}
pub fn letters_of_nicks(card: &hots_replay_card::Card) {
    card.players.iter().for_each(|player| letters_of(&player.nick));
}
/// Once a picture: what has been read since goes into use.
pub fn more_letters(context: &egui::Context) {
    if HAS_COME.swap(false, Relaxed) {
        install_fonts(context);
    }
}

/// Segoe UI Variable / Segoe UI Semibold / Cascadia Mono when the system
/// provides them; egui's bundled fonts stay as fallbacks (Cyrillic, emoji)
/// and Phosphor stays available for icons in every family.
fn install_fonts(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let proportional_fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let regular = read_system_font("SegUIVar.ttf").or_else(|| read_system_font("segoeui.ttf"));
    if let Some(bytes) = regular {
        fonts
            .font_data
            .insert("tf-regular".into(), FontData::from_owned(bytes).into());
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "tf-regular".into());
        }
    }
    let mut semibold_family = Vec::new();
    if let Some(bytes) = read_system_font("seguisb.ttf") {
        fonts
            .font_data
            .insert("tf-semibold".into(), FontData::from_owned(bytes).into());
        semibold_family.push("tf-semibold".to_owned());
    }
    semibold_family.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or(proportional_fallbacks),
    );
    fonts.families.insert(semibold(), semibold_family);
    if let Some(bytes) = read_system_font("CascadiaMono.ttf") {
        fonts
            .font_data
            .insert("tf-mono".into(), FontData::from_owned(bytes).into());
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.insert(0, "tf-mono".into());
        }
    }
    for (name, font) in MORE.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        fonts.font_data.insert((*name).to_owned(), font.clone());
        for family in fonts.families.values_mut() {
            family.push((*name).to_owned());
        }
    }
    context.set_fonts(fonts);
}

pub fn apply(context: &egui::Context, theme: Theme) {
    let fonts_id = egui::Id::new("tank-field-fonts-installed");
    if !context.data(|data| data.get_temp::<bool>(fonts_id).unwrap_or(false)) {
        install_fonts(context);
        context.data_mut(|data| data.insert_temp(fonts_id, true));
    }
    context.data_mut(|d| d.insert_temp(egui::Id::new("tf-theme"), theme));
    let p = theme.palette();
    let dark = p.dark;
    let mut style = (*context.style()).clone();
    style.text_styles = BTreeMap::from([
        (TextStyle::Heading, FontId::new(20.0, semibold())),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    style.spacing.interact_size = egui::vec2(32.0, 30.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.slider_width = 200.0;
    style.spacing.combo_width = 200.0;
    style.spacing.icon_width = 16.0;
    style.spacing.icon_width_inner = 9.0;
    style.spacing.scroll = egui::style::ScrollStyle::thin();
    style.interaction.tooltip_delay = 0.35;
    style.interaction.selectable_labels = false;

    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = None;
    visuals.panel_fill = p.base;
    visuals.window_fill = p.overlay;
    visuals.window_stroke = egui::Stroke::new(1.0, p.stroke_strong);
    visuals.window_corner_radius = 10.0.into();
    visuals.menu_corner_radius = 8.0.into();
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 32,
        spread: 0,
        color: p.shadow,
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: p.shadow,
    };
    visuals.faint_bg_color = p.layer_raised;
    visuals.extreme_bg_color = if dark {
        Color32::from_rgb(20, 20, 24)
    } else {
        Color32::WHITE
    };
    visuals.code_bg_color = p.layer_raised;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warning;
    visuals.error_fg_color = p.danger;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = egui::Stroke::new(1.0, p.text);
    visuals.text_cursor.stroke = egui::Stroke::new(2.0, p.accent);
    visuals.indent_has_left_vline = false;
    visuals.striped = false;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;

    let radius: egui::CornerRadius = 6.0.into();
    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = p.layer;
    w.noninteractive.weak_bg_fill = p.layer;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.stroke);
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text_secondary);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = p.control;
    w.inactive.weak_bg_fill = p.control;
    w.inactive.bg_stroke = egui::Stroke::new(1.0, p.stroke);
    w.inactive.fg_stroke = egui::Stroke::new(1.0, p.text);
    w.inactive.corner_radius = radius;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = p.control_hover;
    w.hovered.weak_bg_fill = p.control_hover;
    w.hovered.bg_stroke = egui::Stroke::new(1.0, p.stroke_strong);
    w.hovered.fg_stroke = egui::Stroke::new(1.0, p.text);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.control_pressed;
    w.active.weak_bg_fill = p.control_pressed;
    w.active.bg_stroke = egui::Stroke::new(1.0, p.accent);
    w.active.fg_stroke = egui::Stroke::new(1.0, p.text);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.control_hover;
    w.open.weak_bg_fill = p.control_hover;
    w.open.bg_stroke = egui::Stroke::new(1.0, p.stroke_strong);
    w.open.fg_stroke = egui::Stroke::new(1.0, p.text);
    w.open.corner_radius = radius;

    style.visuals = visuals;
    context.set_style(style);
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
