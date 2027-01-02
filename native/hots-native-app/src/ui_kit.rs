//! Fluent-style building blocks for Tank Field's immediate-mode chrome:
//! icon buttons with animated hover, keycaps, segmented controls, toggle
//! switches, settings cards, menu rows and acrylic frames.
use crate::theme::{self, Palette};
use eframe::egui::{
    self, epaint::Shadow, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

pub fn pal(ui: &Ui) -> Palette {
    theme::current(ui.ctx())
}

pub fn semibold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(theme::semibold()).size(size)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let a = a.to_array();
    let b = b.to_array();
    let channel = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(channel(0), channel(1), channel(2), channel(3))
}

pub fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0, 1.0))
}

/// Docked "layer" card on the Mica base.
pub fn layer_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.layer)
        .stroke(Stroke::new(1.0, p.stroke))
        .corner_radius(8)
        .inner_margin(Margin::same(10))
}

/// Floating acrylic surface above the 3D viewport.
pub fn acrylic_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.overlay)
        .stroke(Stroke::new(1.0, p.stroke_strong))
        .corner_radius(10)
        .inner_margin(Margin::same(5))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: p.shadow,
        })
}

fn hover_t(ui: &Ui, response: &Response) -> f32 {
    ui.ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12)
}

/// Rich tooltip: bold title, optional keycap shortcut, optional description.
pub fn tip(response: Response, title: &str, shortcut: Option<&str>, body: Option<&str>) -> Response {
    let show = |ui: &mut Ui| {
        let p = pal(ui);
        ui.set_max_width(320.0);
        ui.horizontal(|ui| {
            ui.label(semibold(title, 13.5).color(p.text));
            if let Some(shortcut) = shortcut {
                ui.add_space(6.0);
                shortcut_keys(ui, shortcut);
            }
        });
        if let Some(body) = body {
            ui.label(RichText::new(body).size(12.5).color(p.text_secondary));
        }
    };
    if response.enabled() {
        response.on_hover_ui(show)
    } else {
        response.on_disabled_hover_ui(show)
    }
}

/// Square icon button (32 px) with animated hover and a selected state.
pub fn icon_button(
    ui: &mut Ui,
    icon: &str,
    selected: bool,
    enabled: bool,
    title: &str,
    shortcut: Option<&str>,
) -> Response {
    icon_button_sized(ui, icon, 32.0, selected, enabled, title, shortcut, None)
}

#[allow(clippy::too_many_arguments)]
pub fn icon_button_sized(
    ui: &mut Ui,
    icon: &str,
    side: f32,
    selected: bool,
    enabled: bool,
    title: &str,
    shortcut: Option<&str>,
    body: Option<&str>,
) -> Response {
    let p = pal(ui);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), sense);
    let response = if enabled {
        response
    } else {
        // Keep the tooltip available on disabled buttons.
        response
    };
    if ui.is_rect_visible(rect) {
        let t = if enabled { hover_t(ui, &response) } else { 0.0 };
        let pressed = enabled && response.is_pointer_button_down_on();
        let fill = if selected {
            mix(p.accent_soft, with_alpha(p.accent, 0.42), t * 0.5)
        } else if pressed {
            p.control_pressed
        } else {
            mix(Color32::TRANSPARENT, p.control_hover, t)
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, fill);
        let color = if !enabled {
            with_alpha(p.text_tertiary, 0.55)
        } else if selected {
            if p.dark {
                mix(p.accent, Color32::WHITE, 0.25)
            } else {
                p.accent
            }
        } else {
            mix(p.text_secondary, p.text, t)
        };
        painter.text(
            rect.center() + Vec2::new(0.0, if pressed { 0.5 } else { 0.0 }),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional((side * 0.53).round()),
            color,
        );
    }
    tip(response, title, shortcut, body)
}

/// Text button in Fluent "subtle" or "accent" style.
pub fn button(ui: &mut Ui, icon: Option<&str>, label: &str, accent: bool) -> Response {
    let p = pal(ui);
    let text = match icon {
        Some(icon) => format!("{icon}  {label}"),
        None => label.to_owned(),
    };
    let font = FontId::new(13.5, theme::semibold());
    let galley = ui
        .painter()
        .layout_no_wrap(text, font, if accent { p.on_accent } else { p.text });
    let size = Vec2::new(galley.size().x + 26.0, 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let t = hover_t(ui, &response);
        let pressed = response.is_pointer_button_down_on();
        let (fill, stroke) = if accent {
            (
                mix(p.accent_fill, if p.dark { Color32::WHITE } else { Color32::BLACK }, t * 0.1 + if pressed { 0.1 } else { 0.0 }),
                Stroke::NONE,
            )
        } else {
            (
                if pressed { p.control_pressed } else { mix(p.control, p.control_hover, t) },
                Stroke::new(1.0, p.stroke_strong),
            )
        };
        ui.painter()
            .rect(rect, 6.0, fill, stroke, StrokeKind::Inside);
        ui.painter().galley(
            rect.center() - galley.size() / 2.0,
            galley,
            if accent { p.on_accent } else { p.text },
        );
    }
    response
}

pub fn keycap(ui: &mut Ui, key: &str) -> Response {
    let p = pal(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(key.trim().to_owned(), FontId::proportional(11.5), p.text_secondary);
    let size = Vec2::new((galley.size().x + 10.0).max(19.0), 19.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            4.0,
            p.control,
            Stroke::new(1.0, p.stroke_strong),
            StrokeKind::Inside,
        );
        painter.line_segment(
            [
                Pos2::new(rect.left() + 3.0, rect.bottom() - 0.5),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 0.5),
            ],
            Stroke::new(1.0, p.stroke_strong),
        );
        painter.galley(
            rect.center() - galley.size() / 2.0 - Vec2::new(0.0, 0.5),
            galley,
            p.text_secondary,
        );
    }
    response
}

/// "Ctrl+K" → two keycaps.
pub fn shortcut_keys(ui: &mut Ui, combo: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let keys = combo.split('+').collect::<Vec<_>>();
        // In right-to-left rows the first key must be placed last.
        if ui.layout().prefer_right_to_left() {
            for key in keys.iter().rev() {
                keycap(ui, key);
            }
        } else {
            for key in keys {
                keycap(ui, key);
            }
        }
    });
}

/// Keycaps followed by a muted action label.
pub fn key_hint(ui: &mut Ui, combo: &str, action: &str) {
    let p = pal(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        shortcut_keys(ui, combo);
        ui.label(RichText::new(action).size(12.0).color(p.text_tertiary));
    });
}

/// Win11 toggle switch.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = pal(ui);
    let size = Vec2::new(40.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("switch"), *on, 0.14);
        let hover = hover_t(ui, &response);
        let painter = ui.painter();
        let radius = rect.height() / 2.0;
        if t > 0.5 {
            painter.rect_filled(rect, radius, mix(p.accent_fill, if p.dark { Color32::WHITE } else { Color32::BLACK }, hover * 0.08));
        } else {
            painter.rect(
                rect,
                radius,
                mix(Color32::TRANSPARENT, p.control_hover, hover),
                Stroke::new(1.0, p.text_secondary),
                StrokeKind::Inside,
            );
        }
        let knob_radius = if response.is_pointer_button_down_on() {
            7.0
        } else {
            5.0 + hover
        };
        let x = egui::lerp(
            (rect.left() + radius)..=(rect.right() - radius),
            t,
        );
        painter.circle_filled(
            Pos2::new(x, rect.center().y),
            knob_radius,
            if t > 0.5 { p.on_accent } else { p.text_secondary },
        );
    }
    response
}

/// Pill segmented control with an animated selection indicator.
/// Returns true when the value changed.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    id_salt: &str,
    current: &mut T,
    options: &[(T, &str, Option<Color32>)],
) -> bool {
    let p = pal(ui);
    let font = FontId::proportional(13.0);
    let galleys = options
        .iter()
        .map(|(_, label, _)| ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), p.text))
        .collect::<Vec<_>>();
    let widths = galleys
        .iter()
        .map(|galley| galley.size().x + 22.0)
        .collect::<Vec<_>>();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, 30.0), Sense::hover());
    let id = ui.id().with(id_salt);
    let mut changed = false;
    let mut segment_rects = Vec::with_capacity(options.len());
    let mut x = rect.left() + 2.0;
    for width in &widths {
        segment_rects.push(Rect::from_min_size(
            Pos2::new(x, rect.top() + 2.0),
            Vec2::new(*width, rect.height() - 4.0),
        ));
        x += width;
    }
    let selected_index = options
        .iter()
        .position(|(value, _, _)| value == current)
        .unwrap_or(0);
    let target = segment_rects[selected_index];
    let ctx = ui.ctx().clone();
    let left = ctx.animate_value_with_time(id.with("x"), target.left() - rect.left(), 0.16);
    let width = ctx.animate_value_with_time(id.with("w"), target.width(), 0.16);
    let painter = ui.painter().clone();
    painter.rect(
        rect,
        7.0,
        if p.dark {
            Color32::from_rgba_premultiplied(0, 0, 0, 40)
        } else {
            p.control
        },
        Stroke::new(1.0, p.stroke),
        StrokeKind::Inside,
    );
    let pill = Rect::from_min_size(
        Pos2::new(rect.left() + left, target.top()),
        Vec2::new(width, target.height()),
    );
    painter.rect(
        pill,
        5.0,
        p.layer_raised,
        Stroke::new(1.0, p.stroke_strong),
        StrokeKind::Inside,
    );
    for (index, ((value, label, color), segment)) in
        options.iter().zip(segment_rects.iter()).enumerate()
    {
        let response = ui.interact(*segment, id.with(index), Sense::click());
        if response.clicked() && *current != *value {
            *current = *value;
            changed = true;
        }
        let selected = index == selected_index;
        let text_color = if selected {
            color.unwrap_or(p.text)
        } else if response.hovered() {
            p.text
        } else {
            p.text_secondary
        };
        if selected {
            if let Some(color) = color {
                painter.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(segment.center().x, segment.bottom() - 2.5),
                        Vec2::new(14.0, 3.0),
                    ),
                    1.5,
                    *color,
                );
            }
        }
        painter.text(
            segment.center(),
            Align2::CENTER_CENTER,
            *label,
            font.clone(),
            text_color,
        );
    }
    changed
}

/// Menu row: icon, label, right-aligned shortcut. Works inside popups.
pub fn menu_item(
    ui: &mut Ui,
    icon: &str,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
) -> Response {
    let p = pal(ui);
    let width = ui.available_width().max(200.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), sense);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if enabled && response.hovered() {
            painter.rect_filled(rect, 5.0, p.control_hover);
        }
        let text_color = if enabled { p.text } else { p.text_tertiary };
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(15.0),
            if enabled { p.text_secondary } else { p.text_tertiary },
        );
        painter.text(
            Pos2::new(rect.left() + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            text_color,
        );
        if let Some(shortcut) = shortcut {
            painter.text(
                Pos2::new(rect.right() - 10.0, rect.center().y),
                Align2::RIGHT_CENTER,
                shortcut,
                FontId::proportional(12.0),
                p.text_tertiary,
            );
        }
    }
    response
}

pub fn menu_heading(ui: &mut Ui, text: &str) {
    let p = pal(ui);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(semibold(text, 12.0).color(p.text_tertiary));
    });
    ui.add_space(2.0);
}

/// A line of text from its left centre, cut with "…" where it would be wider.
pub fn line(painter: &egui::Painter, at: Pos2, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = painter.layout_job(job);
    painter.galley(at - Vec2::new(0.0, galley.size().y / 2.0), galley, color);
}

/// Compact "label + switch" row for flyouts.
pub fn switch_row(ui: &mut Ui, icon: &str, label: &str, value: &mut bool) -> bool {
    let p = pal(ui);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        ui.add_space(8.0);
        ui.label(RichText::new(icon).size(15.0).color(p.text_secondary));
        ui.label(RichText::new(label).size(13.5).color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(6.0);
            changed = toggle_switch(ui, value).changed();
        });
    });
    changed
}

/// Win11 Settings card row: icon, title, description, trailing control.
pub fn settings_card(
    ui: &mut Ui,
    icon: &str,
    title: &str,
    description: &str,
    trailing: impl FnOnce(&mut Ui),
) {
    let p = pal(ui);
    Frame::new()
        .fill(p.layer)
        .stroke(Stroke::new(1.0, p.stroke))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_min_height(46.0);
                ui.label(RichText::new(icon).size(20.0).color(p.text_secondary));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(3.0);
                    ui.label(RichText::new(title).size(14.0).color(p.text));
                    if !description.is_empty() {
                        ui.label(RichText::new(description).size(12.0).color(p.text_secondary));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), trailing);
            });
        });
    ui.add_space(3.0);
}

/// InfoBar (Fluent): tinted strip with icon, title and message.
pub fn info_bar(ui: &mut Ui, color: Color32, icon: &str, title: &str, message: &str) {
    let p = pal(ui);
    Frame::new()
        .fill(mix(p.layer, color, if p.dark { 0.14 } else { 0.1 }))
        .stroke(Stroke::new(1.0, with_alpha(color, 0.45)))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(icon).size(16.0).color(color));
                ui.label(semibold(title, 13.5).color(p.text));
                ui.label(RichText::new(message).size(13.0).color(p.text_secondary));
            });
        });
}

/// Mask the four corners of `rect` with `color` so a wgpu-painted scene
/// reads as a rounded card on the Mica base.
pub fn round_corners(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    const STEPS: usize = 8;
    let corners = [
        (rect.left_top(), Vec2::new(1.0, 1.0), std::f32::consts::PI),
        (
            rect.right_top(),
            Vec2::new(-1.0, 1.0),
            1.5 * std::f32::consts::PI,
        ),
        (rect.right_bottom(), Vec2::new(-1.0, -1.0), 0.0),
        (
            rect.left_bottom(),
            Vec2::new(1.0, -1.0),
            0.5 * std::f32::consts::PI,
        ),
    ];
    let mut mesh = egui::Mesh::default();
    for (corner, inward, start) in corners {
        let center = corner + inward * radius;
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, color);
        for step in 0..=STEPS {
            let angle = start + step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            mesh.colored_vertex(center + Vec2::angled(angle) * radius, color);
        }
        for step in 0..STEPS as u32 {
            mesh.add_triangle(base, base + 1 + step, base + 2 + step);
        }
    }
    painter.add(mesh);
}

/// Persistent per-id boolean in egui memory (UI-only state).
pub fn flag(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|data| data.get_temp::<bool>(id).unwrap_or(false))
}

pub fn set_flag(ctx: &egui::Context, id: Id, value: bool) {
    ctx.data_mut(|data| data.insert_temp(id, value));
}

/// A floating window as all of them are: its sign and name at the left, folding and closing at the right, moved by any place that is not a button.
/// Windows that begin at the same place come one beside the other.
pub struct Window<'a> {
    icon: &'static str,
    title: String,
    id: Id,
    open: Option<&'a mut bool>,
    at: Option<Pos2>,
    sizes: bool,
    scrolls: bool,
    inner: egui::Window<'static>,
}
/// Where floating windows begin: the picture without the bars over it. They can be moved anywhere after that.
pub fn free_place(context: &egui::Context, place: Rect) {
    context.data_mut(|data| data.insert_temp(Id::new("floating windows place"), place));
}
pub fn window<'a>(icon: &'static str, title: impl Into<String>, id: &str) -> Window<'a> {
    let id = Id::new(id);
    Window { icon, title: title.into(), id, open: None, at: None, sizes: true, scrolls: false, inner: egui::Window::new("").id(id) }
}
impl<'a> Window<'a> {
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn resizable(mut self, sizes: bool) -> Self {
        self.sizes = sizes;
        self
    }
    pub fn vscroll(mut self, scrolls: bool) -> Self {
        self.scrolls = scrolls;
        self
    }
    pub fn default_pos(mut self, at: impl Into<Pos2>) -> Self {
        self.at = Some(at.into());
        self
    }
    pub fn default_width(mut self, width: f32) -> Self {
        self.inner = self.inner.default_width(width);
        self
    }
    pub fn default_height(mut self, height: f32) -> Self {
        self.inner = self.inner.default_height(height);
        self
    }
    pub fn default_size(mut self, size: impl Into<Vec2>) -> Self {
        self.inner = self.inner.default_size(size);
        self
    }
    pub fn min_size(mut self, size: impl Into<Vec2>) -> Self {
        self.inner = self.inner.min_size(size);
        self
    }
    pub fn fixed_size(mut self, size: impl Into<Vec2>) -> Self {
        self.inner = self.inner.fixed_size(size);
        self
    }
    pub fn anchor(mut self, align: Align2, offset: impl Into<Vec2>) -> Self {
        self.inner = self.inner.anchor(align, offset);
        self
    }
    pub fn show(self, context: &egui::Context, add: impl FnOnce(&mut Ui)) {
        let Self { icon, title, id, open, at, sizes, scrolls, mut inner } = self;
        if open.as_ref().is_some_and(|open| !**open) {
            return;
        }
        let p = theme::current(context);
        let (folded_id, wide_id, seen_id, begins_id) = (id.with("folded"), id.with("wide"), Id::new("floating windows"), id.with("begins"));
        // the others that are open now, by the last picture they were in
        let picture = context.cumulative_pass_nr();
        let others = context.data_mut(|data| {
            let seen: &mut Vec<(Id, u64)> = data.get_temp_mut_or_default(seen_id);
            seen.retain(|(one, last)| *one != id && last + 4 > picture);
            let others = seen.len();
            seen.push((id, picture));
            others
        });
        if let Some(at) = at {
            let step = context.data_mut(|data| *data.get_temp_mut_or_insert_with(begins_id, || others as f32 * 34.0));
            inner = inner.default_pos(at + Vec2::splat(step));
        }
        let mut folded = context.data(|data| data.get_temp(folded_id)).unwrap_or(false);
        let known: f32 = context.data(|data| data.get_temp(wide_id)).unwrap_or(0.0);
        let mut closes = false;
        // one lies over the other and over words of the picture: less glass than a bar has
        let fill = Color32::from_rgb(p.overlay.r(), p.overlay.g(), p.overlay.b()).gamma_multiply(0.985);
        let frame = acrylic_frame(&p).inner_margin(Margin::symmetric(14, 10)).fill(fill);
        // how wide it is shows only when it has been drawn: one that began under a bar goes aside once
        let aside_id = id.with("aside");
        if let Some(Some(to)) = context.data(|data| data.get_temp::<Option<Pos2>>(aside_id)) {
            inner = inner.current_pos(to);
            context.data_mut(|data| data.insert_temp(aside_id, None::<Pos2>));
        }
        let shown = inner.title_bar(false).frame(frame).resizable(sizes && !folded).show(context, |ui| {
            let name = ui.painter().layout_no_wrap(title, FontId::new(15.0, theme::semibold()), p.text);
            let least = name.size().x + 100.0;
            let width = if sizes && !folded { ui.available_width() } else { known }.max(least);
            let (head, _) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::hover());
            let painter = ui.painter();
            painter.text(Pos2::new(head.left(), head.center().y), Align2::LEFT_CENTER, icon, FontId::proportional(18.0), p.accent);
            painter.galley(Pos2::new(head.left() + 26.0, head.center().y - name.size().y / 2.0), name, p.text);
            let place = Rect::from_min_max(Pos2::new(head.right() - 58.0, head.top()), head.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if open.is_some() && icon_button_sized(ui, egui_phosphor::regular::X, 26.0, false, true, "Закрыть", None, None).clicked() {
                    closes = true;
                }
                let (sign, word) = if folded { (egui_phosphor::regular::CARET_DOWN, "Развернуть") } else { (egui_phosphor::regular::CARET_UP, "Свернуть") };
                if icon_button_sized(ui, sign, 26.0, false, true, word, None, None).clicked() {
                    folded = !folded;
                    context.data_mut(|data| data.insert_temp(folded_id, folded));
                }
            });
            if folded {
                return;
            }
            ui.add_space(4.0);
            let body = ui.scope(|ui| {
                if scrolls {
                    let high = if sizes { ui.available_height() } else { context.screen_rect().height() * 0.75 };
                    egui::ScrollArea::vertical().auto_shrink([false, !sizes]).max_height(high.max(160.0)).show(ui, add);
                } else {
                    add(ui);
                }
            });
            let wide = body.response.rect.width();
            if (wide - known).abs() > 0.5 {
                context.data_mut(|data| data.insert_temp(wide_id, wide));
                context.request_repaint();
            }
        });
        if let (Some(shown), Some(_)) = (shown, at) {
            let place: Rect = context.data(|data| data.get_temp(Id::new("floating windows place"))).unwrap_or(context.screen_rect());
            let is = shown.response.rect;
            if known > 0.0 && context.data(|data| data.get_temp::<Option<Pos2>>(aside_id)).is_none() {
                let aside = Pos2::new(is.left().min(place.right() - is.width()).max(place.left()), is.top().min(place.bottom() - is.height()).max(place.top()));
                context.data_mut(|data| data.insert_temp(aside_id, (aside.distance(is.min) > 1.0).then_some(aside)));
                context.request_repaint();
            }
        }
        if let Some(open) = open.filter(|_| closes) {
            *open = false;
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
