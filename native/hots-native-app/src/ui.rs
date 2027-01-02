#[path = "ui_kit.rs"]
pub(crate) mod kit;

use crate::{
    save_control_preferences, save_graphics_preferences,
    theme, CameraMode, NativeApp, PerformancePreset, RenderBackendPreference, Tool, Workspace,
};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};
use egui_phosphor::regular as icons;
use crate::replay_session::ReplayList;

pub(crate) const MAPS: &[(&str, &str)] = &[
    ("Вечная битва", "battlefield-of-eternity"),
    ("Бойня на Браксисе", "braxis-holdout"),
    ("Альтеракский перевал", "alterac-pass"),
    ("Проклятая лощина", "cursed-hollow"),
    ("Драконий край", "dragon-shire"),
    ("Сад ужасов", "garden-of-terror"),
    ("Гробница Королевы Пауков", "tomb-of-the-spider-queen"),
    ("Небесный храм", "sky-temple"),
    ("Ханамура", "hanamura-temple"),
    ("Вольская фабрика", "volskaya-foundry"),
    ("Ядерный полигон", "warhead-junction"),
    ("Бухта Черносерда", "blackhearts-bay"),
    ("Осквернённые святилища", "infernal-shrines"),
];

pub fn map_slug(index: usize) -> &'static str {
    MAPS[index.min(MAPS.len() - 1)].1
}

/// The map with this name, however it is written ("blackheart-s-bay").
pub fn map_index_of(slug: &str) -> Option<usize> {
    let letters = |text: &str| text.chars().filter(char::is_ascii_alphanumeric).collect::<String>();
    MAPS.iter().position(|map| letters(map.1) == letters(slug))
}

/// The map shown; a replay's map may be one that the list of battlegrounds lacks.
fn command_card_shape(rect: Rect) -> [Pos2; 8] {
    let at = |x: f32, y: f32| rect.min + Vec2::new(rect.width() * x, rect.height() * y);
    [
        at(0.22, 0.035),
        at(0.78, 0.035),
        at(0.965, 0.24),
        at(0.91, 0.79),
        at(0.68, 0.97),
        at(0.32, 0.97),
        at(0.09, 0.79),
        at(0.035, 0.24),
    ]
}

pub(crate) fn paint_command_card_image(
    painter: &egui::Painter,
    texture: egui::TextureId,
    rect: Rect,
    tint: Color32,
) {
    let points = command_card_shape(rect);
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: rect.center(),
        uv: Pos2::new(0.5, 0.5),
        color: tint,
    });
    for point in points {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: point,
            uv: Pos2::new(
                (point.x - rect.min.x) / rect.width(),
                (point.y - rect.min.y) / rect.height(),
            ),
            color: tint,
        });
    }
    for index in 0..points.len() as u32 {
        mesh.indices
            .extend_from_slice(&[0, index + 1, (index + 1) % points.len() as u32 + 1]);
    }
    painter.add(mesh);
}

pub(crate) fn paint_command_card_mask(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.add(egui::Shape::convex_polygon(
        command_card_shape(rect).to_vec(),
        color,
        Stroke::NONE,
    ));
}

pub(crate) fn paint_command_card_frame(painter: &egui::Painter, texture: Option<egui::TextureId>, rect: Rect) {
    if let Some(texture) = texture {
        painter.image(
            texture,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

const PORTRAIT_HEX: [(f32, f32); 6] = [
    (0.075, 0.5),
    (0.285, 0.075),
    (0.715, 0.075),
    (0.925, 0.5),
    (0.715, 0.925),
    (0.285, 0.925),
];

pub(crate) fn paint_hex_image(painter: &egui::Painter, texture: egui::TextureId, frame: Rect, tint: Color32) {
    let at = |(x, y): (f32, f32)| frame.min + Vec2::new(frame.width() * x, frame.height() * y);
    let (min_x, max_x, min_y, max_y) = (0.075, 0.925, 0.075, 0.925);
    let aspect = (frame.width() * (max_x - min_x)) / (frame.height() * (max_y - min_y));
    let v_span = (1.0 / aspect).min(1.0);
    let uv_of = |(x, y): (f32, f32)| {
        let fx = (x - min_x) / (max_x - min_x);
        let fy = (y - min_y) / (max_y - min_y);
        Pos2::new(fx, 0.44 + (fy - 0.5) * v_span)
    };
    let mut mesh = egui::Mesh::with_texture(texture);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: frame.center(),
        uv: uv_of((0.5, 0.5)),
        color: tint,
    });
    for point in PORTRAIT_HEX {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: at(point),
            uv: uv_of(point),
            color: tint,
        });
    }
    for index in 0..6_u32 {
        mesh.indices
            .extend_from_slice(&[0, index + 1, (index + 1) % 6 + 1]);
    }
    painter.add(mesh);
}

pub(crate) fn hex_points(frame: Rect) -> Vec<Pos2> {
    PORTRAIT_HEX
        .iter()
        .map(|(x, y)| frame.min + Vec2::new(frame.width() * x, frame.height() * y))
        .collect()
}

/// Retail-style vital bar: dark track, game texture fill, centred value.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_vital_bar(
    ui: &egui::Ui,
    app: &mut NativeApp,
    rect: Rect,
    fraction: f32,
    texture_key: &'static str,
    tint: Color32,
    fallback: Color32,
    text: Option<String>,
) {
    let painter = ui.painter_at(rect.expand(2.0));
    painter.rect(
        rect,
        2.0,
        Color32::from_rgba_premultiplied(6, 7, 10, 230),
        Stroke::new(1.0, Color32::from_rgba_premultiplied(40, 44, 52, 255)),
        egui::StrokeKind::Outside,
    );
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let fill = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.left() + rect.width() * fraction, rect.bottom()),
        );
        if let Some(texture) = hud_texture_id(ui.ctx(), app, texture_key) {
            painter.image(
                texture,
                fill,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(fraction, 1.0)),
                tint,
            );
        } else {
            painter.rect_filled(fill, 2.0, fallback);
        }
    }
    if let Some(text) = text {
        let font = egui::FontId::new((rect.height() * 0.72).clamp(9.0, 12.5), theme::semibold());
        painter.text(
            rect.center() + Vec2::new(0.0, 1.0),
            Align2::CENTER_CENTER,
            &text,
            font.clone(),
            Color32::from_black_alpha(200),
        );
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, Color32::WHITE);
    }
}

fn map_name(app: &NativeApp) -> String {
    if let Some(title) = app.engine.as_ref().filter(|_| app.engine_draws()).and_then(|engine| engine.map_title()) {
        return title;
    }
    MAPS[app.selected_map.min(MAPS.len() - 1)].0.to_owned()
}

pub fn map_count() -> usize {
    MAPS.len()
}

pub fn load_hero_portraits(context: &egui::Context) -> Vec<Option<egui::TextureHandle>> {
    let repo = crate::places::project();
    let root = repo.join("site/lab/game-assets/draft-portraits");
    std::iter::once(None)
        .chain(crate::hero_catalog::heroes().map(|hero| {
            let name = hero.key.as_str();
            let image = if let Some(bytes) = crate::embedded_assets::hero_portrait_bytes(name) {
                image::load_from_memory(bytes).ok()?.to_rgba8()
            } else {
                image::open(root.join(format!("{name}.png")))
                    .ok()?
                    .to_rgba8()
            };
            let size = [image.width() as usize, image.height() as usize];
            Some(context.load_texture(
                format!("hero-{name}"),
                egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
                egui::TextureOptions::LINEAR,
            ))
        }))
        .collect()
}

pub(crate) fn ability_icon_id(
    context: &egui::Context,
    app: &mut NativeApp,
    relative_path: &str,
) -> Option<egui::TextureId> {
    app.runtime_ui_assets.texture(context, relative_path)
}

pub(crate) fn hud_texture_id(
    context: &egui::Context,
    app: &mut NativeApp,
    key: &'static str,
) -> Option<egui::TextureId> {
    let path = crate::runtime_ui_assets::HUD_TEXTURES.iter()
        .find_map(|(name, path)| (*name == key).then_some(*path))?;
    app.runtime_ui_assets.texture(context, path)
}


// ───────────────────────────── chrome state ─────────────────────────────
// UI-only state lives in egui memory so `NativeApp` keeps its data model.

const PALETTE_ID: &str = "tf-command-palette";
const SHORTCUTS_ID: &str = "tf-shortcuts-open";
const SETTINGS_SCROLL_ID: &str = "tf-settings-scroll-to";

pub(crate) fn palette_of(app: &NativeApp) -> theme::Palette {
    app.theme.palette()
}

fn workspace_label(workspace: Workspace) -> &'static str {
    match workspace {
        Workspace::Tactics => "Тактика",
        Workspace::Replay => "Реплей",
        Workspace::Analysis => "Анализ",
        Workspace::Scenarios => "Сценарии",
        Workspace::Team => "Команда",
        Workspace::Settings => "Настройки",
    }
}

const CAMERA_MODES: [CameraMode; 7] = [
    CameraMode::Fit,
    CameraMode::Top,
    CameraMode::Game,
    CameraMode::Hero,
    CameraMode::Free,
    CameraMode::Third,
    CameraMode::First,
];

fn camera_mode_meta(mode: CameraMode) -> (&'static str, &'static str, &'static str) {
    match mode {
        CameraMode::Fit => (icons::FRAME_CORNERS, "Вписать карту", "Ctrl+1"),
        CameraMode::Top => (icons::TARGET, "Вид сверху", "Ctrl+2"),
        CameraMode::Game => (icons::GAME_CONTROLLER, "Игровая камера", "Ctrl+3"),
        CameraMode::Hero => (icons::USER_FOCUS, "Камера героя", "Ctrl+4"),
        CameraMode::Free => (icons::CAMERA_ROTATE, "Свободная камера", "Ctrl+5"),
        CameraMode::Third => (icons::CUBE, "От третьего лица", "Ctrl+6"),
        CameraMode::First => (icons::EYE, "От первого лица", "Ctrl+7"),
    }
}

const REPLAY_TOOLS: [(Tool, &str, &str, &str); 7] = [
    (Tool::Select, icons::CURSOR, "Выбор", "1"),
    (Tool::Move, icons::PATH, "Маршрут", "2"),
    (Tool::Line, icons::LINE_SEGMENT, "Линия", "3"),
    (Tool::Arrow, icons::ARROW_UP_RIGHT, "Стрелка", "4"),
    (Tool::Zone, icons::CIRCLE, "Зона", "5"),
    (Tool::Vision, icons::EYE, "Обзор", "6"),
    (Tool::Erase, icons::ERASER, "Стереть", "7"),
];

fn fog_state(app: &NativeApp) -> Option<u8> {
    app.show_game_fog.then_some(app.fog_team)
}

/// One source of truth for the fog of war: off, or seen through one team.
fn set_fog(app: &mut NativeApp, state: Option<u8>) {
    match state {
        None => {
            app.show_game_fog = false;
            app.blue_vision = false;
            app.red_vision = false;
        }
        Some(team) => {
            app.show_game_fog = true;
            app.fog_team = team;
            app.blue_vision = team == hots_replay_core::TEAM_BLUE;
            app.red_vision = team == hots_replay_core::TEAM_RED;
        }
    }
}

fn toggle_theme(context: &egui::Context, app: &mut NativeApp) {
    set_theme(context, app, app.theme.next());
}

fn set_theme(context: &egui::Context, app: &mut NativeApp, theme: theme::Theme) {
    app.theme = theme;
    theme::apply(context, theme);
    if let Err(error) = theme.save() {
        eprintln!("Не удалось сохранить тему: {error}");
    }
}

fn toggle_settings(app: &mut NativeApp) {
    app.workspace = if app.workspace == Workspace::Settings {
        Workspace::Tactics
    } else {
        Workspace::Settings
    };
}

fn clear_plan(app: &mut NativeApp) {
    app.plan_marks.clear();
    app.redo_marks.clear();
    app.draft_mark = None;
    app.undo_depth = 0;
    app.redo_depth = 0;
}

fn save_graphics(app: &NativeApp) {
    save_graphics_preferences(
        app.render_backend_preference,
        app.performance_preset,
        app.show_fps,
        app.render_shadows,
        app.render_effects,
    );
}

fn roster_hero(app: &NativeApp, blue: bool, slot: usize) -> usize {
    crate::engine_ui::roster(app, slot as u32 + if blue { 1 } else { 6 })
}

pub(crate) fn hero_name_role(index: usize) -> (&'static str, &'static str) {
    crate::hero_catalog::hero(index)
        .map(|hero| (hero.name.as_str(), hero.role.as_str()))
        .unwrap_or(("Пустой слот", ""))
}

/// Name and role of a slot's hero; a replay's hero that the catalog lacks has the name the replay gives it.
fn slot_name_role(app: &NativeApp, blue: bool, slot: usize) -> (String, &'static str) {
    let index = roster_hero(app, blue, slot);
    let (name, role) = hero_name_role(index);
    let unit_id = slot as u32 + if blue { 1 } else { 6 };
    if let Some(hero) = app.engine_draws().then(|| crate::engine_ui::hero(app, unit_id)).flatten() {
        let name = crate::engine_ui::nick(app, unit_id).map_or_else(|| hero.name.clone(), |nick| format!("{nick} · {}", hero.name));
        return (name, hero.role);
    }
    (name.to_owned(), role)
}

/// Select a roster slot; `focus` also moves the camera to the hero.
fn select_slot(app: &mut NativeApp, blue: bool, slot: usize, focus: bool) {
    app.selected_unit = Some((blue, slot));
    app.fog_team = if blue {
        hots_replay_core::TEAM_BLUE
    } else {
        hots_replay_core::TEAM_RED
    };
    if app.engine_draws() {
        crate::engine_ui::choose(app, slot as u32 + if blue { 1 } else { 6 });
    }
    if focus {
        let unit_id = if blue {
            slot as u32 + 1
        } else {
            slot as u32 + 6
        };
        focus_camera_on_unit(app, unit_id);
    }
}

fn focus_camera_on_unit(app: &mut NativeApp, unit_id: u32) {
    if app.engine_draws() {
        crate::engine_ui::focus(app, unit_id);
        return;
    }
}

/// Retail party-frame banner for a hero, if the game provides one.
fn party_frame_texture(
    context: &egui::Context,
    app: &mut NativeApp,
    hero_index: usize,
) -> Option<egui::TextureId> {
    let hero = crate::hero_catalog::hero(hero_index)?;
    for path in crate::runtime_ui_assets::party_frame_candidates(&hero.id, &hero.unit_type) {
        if app.runtime_ui_assets.failure(&path).is_some() {
            continue;
        }
        return app.runtime_ui_assets.texture(context, &path);
    }
    None
}

// ─────────────────────────── keyboard shortcuts ───────────────────────────

fn global_shortcuts(context: &egui::Context, app: &mut NativeApp) {
    use egui::{Key, Modifiers};
    if context.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K)) {
        let mut state = palette_state(context);
        state = if state.open {
            PaletteState::default()
        } else {
            PaletteState::opened()
        };
        set_palette_state(context, state);
    }
    if context.wants_keyboard_input() {
        return;
    }
    let edits_a_map = edits_a_map(app);
    let (redo, undo, settings, help) = context.input_mut(|input| {
        let redo = !edits_a_map
            && (input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || input.consume_key(Modifiers::COMMAND, Key::Y));
        let undo = !edits_a_map && input.consume_key(Modifiers::COMMAND, Key::Z);
        let settings = input.consume_key(Modifiers::COMMAND, Key::Comma);
        let help = input.consume_key(Modifiers::NONE, Key::F1);
        (redo, undo, settings, help)
    });
    if redo && app.redo_depth > 0 {
        app.redo();
    }
    if undo && app.undo_depth > 0 {
        app.undo();
    }
    if settings {
        toggle_settings(app);
    }
    if help {
        let id = egui::Id::new(SHORTCUTS_ID);
        kit::set_flag(context, id, !kit::flag(context, id));
    }
}

/// The map's editor has the screen: it has a way back and a "play" of its own.
fn edits_a_map(app: &NativeApp) -> bool {
    #[cfg(all(windows, feature = "engine"))]
    return crate::map_editor::screen_is_its(app);
    #[cfg(not(all(windows, feature = "engine")))]
    return {
        let _ = app;
        false
    };
}

/// Workspace shortcuts (Tactics / Replay). Runs before the viewport so
/// Ctrl+digit never reaches the ability hotkeys.
pub fn command_bar(context: &egui::Context, app: &mut NativeApp) {
    use egui::{Key, Modifiers};
    if context.wants_keyboard_input() {
        return;
    }
    const DIGITS: [Key; 7] = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
    ];
    let game = crate::engine_ui::has_the_keys(app); // Ctrl and a digit take a talent there, the plain ones use it
    let (camera, left, right, talents) = context.input_mut(|input| {
        (
            (0..CAMERA_MODES.len()).find(|&n| !game && input.consume_key(Modifiers::COMMAND, DIGITS[n])),
            input.consume_key(Modifiers::COMMAND, Key::OpenBracket),
            input.consume_key(Modifiers::COMMAND, Key::CloseBracket),
            input.consume_key(Modifiers::COMMAND, Key::T),
        )
    });
    if let Some(index) = camera {
        app.set_camera_mode(CAMERA_MODES[index]);
    }
    if left {
        app.left_panel_open = !app.left_panel_open;
    }
    if right {
        app.right_panel_open = !app.right_panel_open;
    }
    if talents && app.workspace == Workspace::Tactics && app.selected_unit.is_some() {
        #[cfg(all(windows, feature = "engine"))]
        if let Some(engine) = &mut app.engine { engine.box_of_sand.turn_talents(); }
    }
    if app.workspace == Workspace::Replay && !game {
        let choosing = app.engine.as_ref().is_some_and(|engine| engine.is_choosing()); // the digits answer there (ar/choices.rs)
        let (play, home, tool) = context.input_mut(|input| {
            (
                input.consume_key(Modifiers::NONE, Key::Space),
                input.consume_key(Modifiers::NONE, Key::Home),
                (0..REPLAY_TOOLS.len()).find(|&n| !choosing && input.consume_key(Modifiers::NONE, DIGITS[n])),
            )
        });
        #[cfg(all(windows, feature = "engine"))]
        if let Some(engine) = &mut app.engine {
            use hots_play::play::live::Command;
            if play { engine.send(if engine.playing { Command::Pause } else { Command::Play }); }
            if home { engine.send(Command::Seek(1)); }
        }
        if let Some(index) = tool {
            app.tool = REPLAY_TOOLS[index].0;
        }
    }
}

// ───────────────────────────── navigation rail ─────────────────────────────

fn nav_item(ui: &mut egui::Ui, icon: &str, label: &str, selected: bool, tip: &str, shortcut: Option<&str>) -> egui::Response {
    let p = kit::pal(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(48.0, 50.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
        let select = ui
            .ctx()
            .animate_bool_with_time(response.id.with("select"), selected, 0.18);
        let painter = ui.painter();
        let fill = if selected {
            p.control_hover
        } else {
            kit::mix(Color32::TRANSPARENT, p.control, hover)
        };
        painter.rect_filled(rect, 6.0, fill);
        if select > 0.01 {
            let height = 18.0 * select;
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(rect.left() + 1.5, rect.center().y),
                    Vec2::new(3.0, height),
                ),
                1.5,
                p.accent,
            );
        }
        let color = if selected {
            p.text
        } else {
            kit::mix(p.text_secondary, p.text, hover)
        };
        painter.text(
            Pos2::new(rect.center().x, rect.top() + 18.0),
            Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(19.0),
            if selected && p.dark {
                kit::mix(p.accent, Color32::WHITE, 0.3)
            } else if selected {
                p.accent
            } else {
                color
            },
        );
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 11.0),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(10.5),
            color,
        );
    }
    kit::tip(response, tip, shortcut, None)
}

fn navigation_rail(context: &egui::Context, app: &mut NativeApp) {
    let p = palette_of(app);
    egui::SidePanel::left("nav_rail")
        .exact_width(60.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(p.base)
                .inner_margin(egui::Margin { left: 6, right: 6, top: 9, bottom: 10 }),
        )
        .show(context, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.vertical_centered(|ui| {
                let (mark, mark_response) =
                    ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                ui.painter().rect_filled(mark, 9.0, p.accent_fill);
                ui.painter().text(
                    mark.center(),
                    Align2::CENTER_CENTER,
                    icons::SHIELD_CHEVRON,
                    egui::FontId::proportional(20.0),
                    p.on_accent,
                );
                kit::tip(
                    mark_response,
                    "Tank Field",
                    None,
                    Some("Тактический симулятор Heroes of the Storm"),
                );
                ui.add_space(12.0);
                for (workspace, icon, tip) in [
                    (Workspace::Tactics, icons::SWORD, "Тактика: управление героями на карте"),
                    (Workspace::Replay, icons::FILM_STRIP, "Открыть список реплеев"),
                    (Workspace::Analysis, icons::CHART_LINE, "Анализ: разбор сыгранного матча"),
                    (Workspace::Scenarios, icons::PUZZLE_PIECE, "Сценарии: тренировочные карты и ситуации"),
                    (Workspace::Team, icons::USERS_THREE, "Команда: общие реплеи, профили игроков, приглашения сыграть"),
                ] {
                    if matches!(workspace, Workspace::Scenarios | Workspace::Analysis | Workspace::Team) && !crate::engine_ui::IS_BUILT_IN {
                        continue;
                    }
                    if nav_item(
                        ui,
                        icon,
                        workspace_label(workspace),
                        app.workspace == workspace,
                        tip,
                        None,
                    )
                    .clicked()
                    {
                        app.workspace = workspace;
                        app.replay_list_open = workspace == Workspace::Replay;
                    }
                }
            });
            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                if nav_item(
                    ui,
                    icons::GEAR_SIX,
                    "Опции",
                    app.workspace == Workspace::Settings,
                    "Настройки",
                    Some("Ctrl+,"),
                )
                .clicked()
                {
                    toggle_settings(app);
                }
                if nav_item(
                    ui,
                    if app.theme.palette().dark { icons::MOON } else { icons::SUN },
                    "Тема",
                    false,
                    app.theme.action(),
                    None,
                )
                .clicked()
                {
                    toggle_theme(context, app);
                }
                let shortcuts_id = egui::Id::new(SHORTCUTS_ID);
                let shortcuts_open = kit::flag(context, shortcuts_id);
                if nav_item(
                    ui,
                    icons::KEYBOARD,
                    "Клавиши",
                    shortcuts_open,
                    "Сочетания клавиш",
                    Some("F1"),
                )
                .clicked()
                {
                    kit::set_flag(context, shortcuts_id, !shortcuts_open);
                }
                if nav_item(
                    ui,
                    icons::MAGNIFYING_GLASS,
                    "Поиск",
                    palette_state(context).open,
                    "Командная палитра",
                    Some("Ctrl+K"),
                )
                .clicked()
                {
                    set_palette_state(context, PaletteState::opened());
                }
            });
        });
}

// ─────────────────────────────── top bar ───────────────────────────────

pub fn top_menu(context: &egui::Context, app: &mut NativeApp) {
    global_shortcuts(context, app);
    navigation_rail(context, app);
    let p = palette_of(app);
    egui::TopBottomPanel::top("menu_bar")
        .exact_height(50.0)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(p.base)
                .inner_margin(egui::Margin { left: 6, right: 10, top: 0, bottom: 0 }),
        )
        .show(context, |ui| {
            let bar = ui.max_rect();
            let mut left_edge = bar.left();
            let mut right_edge = bar.right();
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                breadcrumb(ui, app);
                left_edge = ui.min_rect().right();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    top_bar_actions(context, ui, app);
                    right_edge = ui.min_rect().left();
                });
            });
            let width = (right_edge - left_edge - 40.0).min(380.0);
            if width >= 190.0 {
                let center_x = bar.center().x.clamp(
                    left_edge + 20.0 + width / 2.0,
                    right_edge - 20.0 - width / 2.0,
                );
                let rect = Rect::from_center_size(
                    Pos2::new(center_x, bar.center().y),
                    Vec2::new(width, 32.0),
                );
                search_box(ui, rect);
            }
        });
    command_palette(context, app);
    shortcuts_window(context, app);
}

fn search_box(ui: &mut egui::Ui, rect: Rect) {
    let p = kit::pal(ui);
    let response = ui.interact(rect, egui::Id::new("tf-search-box"), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let painter = ui.painter();
    painter.rect(
        rect,
        7.0,
        kit::mix(p.control, p.control_hover, hover),
        Stroke::new(1.0, p.stroke),
        egui::StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(rect.left() + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        icons::MAGNIFYING_GLASS,
        egui::FontId::proportional(15.0),
        p.text_tertiary,
    );
    painter.text(
        Pos2::new(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        if rect.width() > 300.0 {
            "Поиск команд, героев и карт"
        } else {
            "Поиск"
        },
        egui::FontId::proportional(13.5),
        p.text_tertiary,
    );
    let mut keys = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(
                Pos2::new(rect.right() - 70.0, rect.top()),
                Pos2::new(rect.right() - 8.0, rect.bottom()),
            ))
            .layout(Layout::right_to_left(Align::Center)),
    );
    keys.spacing_mut().item_spacing.x = 3.0;
    kit::keycap(&mut keys, "K");
    kit::keycap(&mut keys, "Ctrl");
    if response.clicked() {
        set_palette_state(ui.ctx(), PaletteState::opened());
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn breadcrumb(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = palette_of(app);
    ui.add_space(4.0);
    if app.workspace == Workspace::Settings {
        if kit::icon_button(ui, icons::ARROW_LEFT, false, true, "Назад к тактике", Some("Ctrl+,"))
            .clicked()
        {
            app.workspace = Workspace::Tactics;
        }
        ui.label(RichText::new("Tank Field").size(14.0).color(p.text_secondary));
        return;
    }
    ui.label(RichText::new(workspace_label(app.workspace)).size(14.0).color(p.text_secondary));
    if matches!(app.workspace, Workspace::Scenarios | Workspace::Analysis | Workspace::Team) {
        return;
    }
    ui.label(RichText::new(icons::CARET_RIGHT).size(12.0).color(p.text_tertiary));
    let button = ui.add(
        egui::Button::new(
            RichText::new(format!(
                "{}  {}  {}",
                icons::MAP_TRIFOLD,
                map_name(app),
                icons::CARET_DOWN
            ))
            .family(theme::semibold())
            .size(14.0)
            .color(p.text),
        )
        .frame_when_inactive(false)
        .min_size(Vec2::new(0.0, 32.0)),
    );
    #[cfg(all(windows, feature = "engine"))]
    if app.engine_draws() {
        if kit::tip(button, "Выбрать карту или арену", None, None).clicked() {
            crate::engine_training::open(app);
        }
    }
}

fn bar_separator(ui: &mut egui::Ui) {
    let p = kit::pal(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, 22.0), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0, p.stroke_strong),
    );
}

/// Right side of the top bar, laid out right-to-left.
fn top_bar_actions(context: &egui::Context, ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = palette_of(app);
    if app.show_fps {
        let color = if app.measured_fps >= 55.0 {
            p.success
        } else if app.measured_fps >= 28.0 {
            p.warning
        } else {
            p.danger
        };
        let text = format!("{:.0} FPS", app.measured_fps);
        let galley = ui.painter().layout_no_wrap(
            text,
            egui::FontId::new(12.5, theme::semibold()),
            p.text_secondary,
        );
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(galley.size().x + 28.0, 24.0),
            Sense::hover(),
        );
        ui.painter().rect_filled(rect, 12.0, p.control);
        ui.painter()
            .circle_filled(Pos2::new(rect.left() + 11.0, rect.center().y), 3.5, color);
        ui.painter().galley(
            Pos2::new(rect.left() + 19.0, rect.center().y - galley.size().y / 2.0),
            galley,
            p.text_secondary,
        );
        kit::tip(
            response,
            "Частота кадров",
            None,
            Some("Сглаженное значение за полсекунды. Отключается в настройках."),
        );
    }
    let more = kit::icon_button(ui, icons::DOTS_THREE_VERTICAL, false, true, "Ещё", None);
    egui::Popup::menu(&more).width(250.0).show(|ui| {
        if kit::menu_item(ui, icons::FOLDER_OPEN, "Открыть реплей", None, true).clicked() {
            app.workspace = Workspace::Replay;
            app.replay_list_open = true;
        }
        kit::tip(
            kit::menu_item(ui, icons::FLOPPY_DISK, "Сохранить план", None, false),
            "Сохранение плана",
            None,
            Some("Экспорт плана в файл пока не поддерживается."),
        );
        if kit::menu_item(
            ui,
            icons::BROOM,
            "Очистить план",
            None,
            !app.plan_marks.is_empty(),
        )
        .clicked()
        {
            clear_plan(app);
        }
        kit::tip(
            kit::menu_item(ui, icons::TRASH, "Удалить выбранное", None, false),
            "Удаление пометки",
            None,
            Some("Выберите инструмент «Стереть» (7) и щёлкните по пометке."),
        );
        ui.separator();
        if kit::menu_item(ui, icons::MAGNIFYING_GLASS, "Командная палитра", Some("Ctrl+K"), true)
            .clicked()
        {
            set_palette_state(context, PaletteState::opened());
        }
        if kit::menu_item(ui, icons::KEYBOARD, "Сочетания клавиш", Some("F1"), true).clicked() {
            kit::set_flag(context, egui::Id::new(SHORTCUTS_ID), true);
        }
        if kit::menu_item(ui, icons::GEAR_SIX, "Настройки", Some("Ctrl+,"), true).clicked() {
            app.workspace = Workspace::Settings;
        }
        ui.separator();
        if kit::menu_item(ui, icons::SIGN_OUT, "Выход", Some("Alt+F4"), true).clicked() {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
    if !matches!(app.workspace, Workspace::Settings | Workspace::Scenarios | Workspace::Analysis | Workspace::Team) {
        bar_separator(ui);
        let layers = kit::icon_button(
            ui,
            icons::STACK,
            false,
            true,
            "Слои карты и панели",
            None,
        );
        egui::Popup::menu(&layers)
            .width(290.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                if app.engine_draws() {
                    kit::menu_heading(ui, "Картинка движка");
                    crate::engine_ui::panel_switches(ui, app);
                }
                kit::menu_heading(ui, "Панели");
                kit::switch_row(ui, icons::USERS, "Синяя команда", &mut app.left_panel_open);
                kit::switch_row(ui, icons::USERS, "Красная команда", &mut app.right_panel_open);
            });
        bar_separator(ui);
    }
    if edits_a_map(app) {
        choose_build(ui, app);
        return;
    }
    if kit::icon_button(
        ui,
        icons::ARROW_CLOCKWISE,
        false,
        app.redo_depth > 0,
        "Вернуть",
        Some("Ctrl+Y"),
    )
    .clicked()
    {
        app.redo();
    }
    if kit::icon_button(
        ui,
        icons::ARROW_COUNTER_CLOCKWISE,
        false,
        app.undo_depth > 0,
        "Отменить",
        Some("Ctrl+Z"),
    )
    .clicked()
    {
        app.undo();
    }
    if crate::engine_ui::IS_BUILT_IN {
        ui.add_space(4.0);
        let play = kit::button(ui, Some(icons::PLAY), "Играть", true);
        if kit::tip(play, "Играть на весь экран", Some("F11"), Some("Открытый матч или песочница, без панелей клиента.")).clicked() {
            crate::engine_play::start(app);
        }
        choose_build(ui, app);
    }
}

/// Beside "Играть": the version of the game the engine runs, and the others there are.
fn choose_build(ui: &mut egui::Ui, app: &mut NativeApp) {
    let (own, p) = (crate::replay_passport::own_build(), kit::pal(ui));
    let text = RichText::new(format!("{own}  {}", icons::CARET_DOWN)).size(13.0).color(p.text_secondary);
    let button = ui.add(egui::Button::new(text).frame_when_inactive(false).min_size(Vec2::new(0.0, 32.0)));
    let button = kit::tip(button, "Версия игры", None, Some("Реплей другой версии клиент открывает сам. При смене версии клиент перезапустится"));
    egui::Popup::menu(&button).width(240.0).show(|ui| {
        kit::menu_heading(ui, "Версия игры");
        for build in crate::replay_passport::builds() {
            let icon = if build == own { icons::CHECK } else { "" };
            let what = if crate::engine_ui::has_sandbox(build) { "реплеи и песочница" } else { "только реплеи" };
            if kit::menu_item(ui, icon, &format!("{build}: {what}"), None, true).clicked() && build != own {
                crate::engine_ui::change_build(app, build);
            }
        }
    });
}

// ───────────────────────────── command palette ─────────────────────────────

#[derive(Clone, Default)]
struct PaletteState {
    open: bool,
    query: String,
    cursor: usize,
    focus: bool,
}

impl PaletteState {
    fn opened() -> Self {
        Self {
            open: true,
            focus: true,
            ..Self::default()
        }
    }
}

fn palette_state(context: &egui::Context) -> PaletteState {
    context.data(|data| {
        data.get_temp::<PaletteState>(egui::Id::new(PALETTE_ID))
            .unwrap_or_default()
    })
}

fn set_palette_state(context: &egui::Context, state: PaletteState) {
    context.data_mut(|data| data.insert_temp(egui::Id::new(PALETTE_ID), state));
}

#[derive(Clone, Copy)]
enum PaletteAction {
    Workspace(Workspace),
    Map(usize),
    Camera(CameraMode),
    Fog(Option<u8>),
    Panel(bool),
    Hero(bool, usize),
    Talents,
    Theme,
    Shortcuts,
    Undo,
    Redo,
    ClearPlan,
    Fps,
    Shadows,
    Effects,
    Exit,
}

struct PaletteEntry {
    icon: &'static str,
    title: String,
    group: &'static str,
    shortcut: Option<&'static str>,
    action: PaletteAction,
}

fn palette_entries(app: &NativeApp) -> Vec<PaletteEntry> {
    let mut entries = Vec::new();
    let mut push = |icon, title: String, group, shortcut, action| {
        entries.push(PaletteEntry {
            icon,
            title,
            group,
            shortcut,
            action,
        })
    };
    for (workspace, icon) in [
        (Workspace::Tactics, icons::SWORD),
        (Workspace::Replay, icons::FILM_STRIP),
        (Workspace::Analysis, icons::CHART_LINE),
        (Workspace::Scenarios, icons::PUZZLE_PIECE),
        (Workspace::Team, icons::USERS_THREE),
        (Workspace::Settings, icons::GEAR_SIX),
    ] {
        if matches!(workspace, Workspace::Scenarios | Workspace::Analysis | Workspace::Team) && !crate::engine_ui::IS_BUILT_IN {
            continue;
        }
        push(
            icon,
            format!("Открыть: {}", workspace_label(workspace)),
            "Режим",
            (workspace == Workspace::Settings).then_some("Ctrl+,"),
            PaletteAction::Workspace(workspace),
        );
    }
    for (index, map) in MAPS.iter().enumerate() {
        push(
            icons::MAP_TRIFOLD,
            format!("Карта: {}", map.0),
            "Поле битвы",
            None,
            PaletteAction::Map(index),
        );
    }
    for mode in CAMERA_MODES {
        let (icon, label, shortcut) = camera_mode_meta(mode);
        push(
            icon,
            format!("Камера: {}", label.to_lowercase()),
            "Камера",
            Some(shortcut),
            PaletteAction::Camera(mode),
        );
    }
    push(
        icons::EYE_SLASH,
        "Туман войны: выключить".into(),
        "Обзор",
        None,
        PaletteAction::Fog(None),
    );
    push(
        icons::EYE,
        "Туман войны: глазами синих".into(),
        "Обзор",
        None,
        PaletteAction::Fog(Some(hots_replay_core::TEAM_BLUE)),
    );
    push(
        icons::EYE,
        "Туман войны: глазами красных".into(),
        "Обзор",
        None,
        PaletteAction::Fog(Some(hots_replay_core::TEAM_RED)),
    );
    push(
        icons::USERS,
        format!(
            "{} панель синих",
            if app.left_panel_open { "Свернуть" } else { "Развернуть" }
        ),
        "Панели",
        Some("Ctrl+["),
        PaletteAction::Panel(true),
    );
    push(
        icons::USERS,
        format!(
            "{} панель красных",
            if app.right_panel_open { "Свернуть" } else { "Развернуть" }
        ),
        "Панели",
        Some("Ctrl+]"),
        PaletteAction::Panel(false),
    );
    for blue in [true, false] {
        for slot in 0..5 {
            let hero = roster_hero(app, blue, slot);
            if hero == 0 {
                continue;
            }
            push(
                icons::USER_FOCUS,
                format!("Герой: {}", hero_name_role(hero).0),
                if blue { "Синие" } else { "Красные" },
                None,
                PaletteAction::Hero(blue, slot),
            );
        }
    }
    if app.selected_unit.is_some() {
        push(
            icons::TREE_STRUCTURE,
            "Открыть таланты героя".into(),
            "Герой",
            Some("Ctrl+T"),
            PaletteAction::Talents,
        );
    }
    push(
        if app.theme.next().palette().dark { icons::MOON } else { icons::SUN },
        app.theme.action().into(),
        "Вид",
        None,
        PaletteAction::Theme,
    );
    push(
        icons::GAUGE,
        format!("{} счётчик FPS", if app.show_fps { "Скрыть" } else { "Показать" }),
        "Вид",
        None,
        PaletteAction::Fps,
    );
    push(
        icons::SUN,
        format!(
            "{} динамические тени",
            if app.render_shadows { "Выключить" } else { "Включить" }
        ),
        "Графика",
        None,
        PaletteAction::Shadows,
    );
    push(
        icons::SPARKLE,
        format!(
            "{} эффекты и частицы",
            if app.render_effects { "Выключить" } else { "Включить" }
        ),
        "Графика",
        None,
        PaletteAction::Effects,
    );
    push(
        icons::KEYBOARD,
        "Сочетания клавиш".into(),
        "Справка",
        Some("F1"),
        PaletteAction::Shortcuts,
    );
    push(
        icons::ARROW_COUNTER_CLOCKWISE,
        "Отменить".into(),
        "Правка",
        Some("Ctrl+Z"),
        PaletteAction::Undo,
    );
    push(
        icons::ARROW_CLOCKWISE,
        "Вернуть".into(),
        "Правка",
        Some("Ctrl+Y"),
        PaletteAction::Redo,
    );
    push(
        icons::BROOM,
        "Очистить план реплея".into(),
        "Правка",
        None,
        PaletteAction::ClearPlan,
    );
    push(
        icons::SIGN_OUT,
        "Выйти из Tank Field".into(),
        "Приложение",
        Some("Alt+F4"),
        PaletteAction::Exit,
    );
    entries
}

fn run_palette_action(context: &egui::Context, app: &mut NativeApp, action: PaletteAction) {
    match action {
        PaletteAction::Workspace(workspace) => {
            app.workspace = workspace;
            app.replay_list_open = workspace == Workspace::Replay;
        }
        PaletteAction::Map(index) => {
            app.selected_map = index;
            #[cfg(all(windows, feature = "engine"))]
            crate::engine_training::begin(app, map_slug(index));
        }
        PaletteAction::Camera(mode) => app.set_camera_mode(mode),
        PaletteAction::Fog(state) => set_fog(app, state),
        PaletteAction::Panel(blue) => {
            if blue {
                app.left_panel_open = !app.left_panel_open;
            } else {
                app.right_panel_open = !app.right_panel_open;
            }
        }
        PaletteAction::Hero(blue, slot) => {
            if matches!(app.workspace, Workspace::Settings | Workspace::Scenarios | Workspace::Analysis | Workspace::Team) {
                app.workspace = Workspace::Tactics;
            }
            select_slot(app, blue, slot, true);
        }
        PaletteAction::Talents => {
            app.workspace = Workspace::Tactics;
            #[cfg(all(windows, feature = "engine"))]
            if let Some(engine) = &mut app.engine { engine.box_of_sand.set_talents(true); }
        }
        PaletteAction::Theme => toggle_theme(context, app),
        PaletteAction::Shortcuts => kit::set_flag(context, egui::Id::new(SHORTCUTS_ID), true),
        PaletteAction::Undo => {
            if app.undo_depth > 0 {
                app.undo();
            }
        }
        PaletteAction::Redo => {
            if app.redo_depth > 0 {
                app.redo();
            }
        }
        PaletteAction::ClearPlan => clear_plan(app),
        PaletteAction::Fps => {
            app.show_fps = !app.show_fps;
            save_graphics(app);
        }
        PaletteAction::Shadows => {
            app.render_shadows = !app.render_shadows;
            save_graphics(app);
        }
        PaletteAction::Effects => {
            app.render_effects = !app.render_effects;
            save_graphics(app);
        }
        PaletteAction::Exit => context.send_viewport_cmd(egui::ViewportCommand::Close),
    }
}

fn command_palette(context: &egui::Context, app: &mut NativeApp) {
    use egui::{Key, Modifiers};
    let mut state = palette_state(context);
    if !state.open {
        return;
    }
    let p = palette_of(app);
    let entries = palette_entries(app);
    let query = state.query.to_lowercase();
    let words = query.split_whitespace().collect::<Vec<_>>();
    let matches = entries
        .iter()
        .filter(|entry| {
            let haystack = format!("{} {}", entry.title, entry.group).to_lowercase();
            words.iter().all(|word| haystack.contains(word))
        })
        .take(80)
        .collect::<Vec<_>>();
    let (down, up, enter, escape) = context.input_mut(|input| {
        (
            input.consume_key(Modifiers::NONE, Key::ArrowDown),
            input.consume_key(Modifiers::NONE, Key::ArrowUp),
            input.consume_key(Modifiers::NONE, Key::Enter),
            input.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if escape {
        set_palette_state(context, PaletteState::default());
        return;
    }
    if matches.is_empty() {
        state.cursor = 0;
    } else {
        if down {
            state.cursor = (state.cursor + 1) % matches.len();
        }
        if up {
            state.cursor = (state.cursor + matches.len() - 1) % matches.len();
        }
        state.cursor = state.cursor.min(matches.len() - 1);
    }
    let pointer_moved = context.input(|input| input.pointer.delta() != Vec2::ZERO);
    let mut chosen = None;
    let id = egui::Id::new(PALETTE_ID);
    let modal = egui::Modal::new(id)
        .backdrop_color(Color32::from_black_alpha(if p.dark { 110 } else { 60 }))
        .frame(kit::acrylic_frame(&p).inner_margin(egui::Margin::same(8)))
        .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 84.0)));
    let response = modal.show(context, |ui| {
        ui.set_width(580.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(icons::MAGNIFYING_GLASS).size(18.0).color(p.text_tertiary));
            let previous = state.query.clone();
            let edit = ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text("Команда, герой, карта или слой…")
                    .frame(false)
                    .font(egui::FontId::proportional(16.5))
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(4, 8)),
            );
            if state.focus {
                edit.request_focus();
                state.focus = false;
            }
            if previous != state.query {
                state.cursor = 0;
            }
        });
        ui.add_space(2.0);
        let line = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [
                Pos2::new(line.left() - 8.0, line.top()),
                Pos2::new(line.right() + 8.0, line.top()),
            ],
            Stroke::new(1.0, p.stroke),
        );
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height(390.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if matches.is_empty() {
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        ui.label(kit::semibold("Ничего не найдено", 14.0).color(p.text));
                        ui.label(
                            RichText::new("Попробуйте «камера», «туман», «карта» или имя героя.")
                                .size(12.5)
                                .color(p.text_secondary),
                        );
                    });
                    ui.add_space(18.0);
                }
                let mut last_group = "";
                for (index, entry) in matches.iter().enumerate() {
                    if query.is_empty() && entry.group != last_group {
                        last_group = entry.group;
                        ui.add_space(if index == 0 { 0.0 } else { 6.0 });
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            ui.label(kit::semibold(entry.group, 12.0).color(p.text_tertiary));
                        });
                    }
                    let width = ui.available_width();
                    let (rect, row) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
                    if row.hovered() && pointer_moved {
                        state.cursor = index;
                    }
                    let active = index == state.cursor;
                    if active {
                        ui.painter().rect_filled(rect, 6.0, p.control_hover);
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                Pos2::new(rect.left() + 1.5, rect.center().y),
                                Vec2::new(3.0, 16.0),
                            ),
                            1.5,
                            p.accent,
                        );
                        if down || up {
                            ui.scroll_to_rect(rect, None);
                        }
                    }
                    ui.painter().text(
                        Pos2::new(rect.left() + 18.0, rect.center().y),
                        Align2::CENTER_CENTER,
                        entry.icon,
                        egui::FontId::proportional(16.0),
                        if active { p.text } else { p.text_secondary },
                    );
                    let title = ui.painter().text(
                        Pos2::new(rect.left() + 36.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &entry.title,
                        egui::FontId::proportional(14.0),
                        p.text,
                    );
                    if !query.is_empty() {
                        ui.painter().text(
                            Pos2::new(title.right() + 10.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            entry.group,
                            egui::FontId::proportional(12.0),
                            p.text_tertiary,
                        );
                    }
                    if let Some(shortcut) = entry.shortcut {
                        let mut keys = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(rect.shrink2(Vec2::new(10.0, 0.0)))
                                .layout(Layout::right_to_left(Align::Center)),
                        );
                        keys.spacing_mut().item_spacing.x = 3.0;
                        for key in shortcut.split('+').rev() {
                            kit::keycap(&mut keys, key);
                        }
                    }
                    if row.clicked() {
                        chosen = Some(entry.action);
                    }
                }
            });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.x = 14.0;
            kit::key_hint(ui, "↑+↓", "выбрать");
            kit::key_hint(ui, "Enter", "выполнить");
            kit::key_hint(ui, "Esc", "закрыть");
        });
    });
    if enter {
        chosen = matches.get(state.cursor).map(|entry| entry.action);
    }
    if response.backdrop_response.clicked() {
        state = PaletteState::default();
    }
    if let Some(action) = chosen {
        state = PaletteState::default();
        set_palette_state(context, state);
        run_palette_action(context, app, action);
        return;
    }
    set_palette_state(context, state);
}

fn shortcuts_window(context: &egui::Context, app: &NativeApp) {
    let id = egui::Id::new(SHORTCUTS_ID);
    let mut open = kit::flag(context, id);
    if !open {
        return;
    }
    let p = palette_of(app);
    kit::window(egui_phosphor::regular::KEYBOARD, "Сочетания клавиш", "tf-shortcuts-window")
        .open(&mut open)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(context, |ui| {
            ui.set_width(660.0);
            let group = |ui: &mut egui::Ui, title: &str, rows: &[(&str, &str)]| {
                ui.label(kit::semibold(title, 13.5).color(p.text));
                ui.add_space(2.0);
                for (keys, action) in rows {
                    kit::key_hint(ui, keys, action);
                }
                ui.add_space(10.0);
            };
            // The hero's keys are the ones of the chosen set (Опции, «Набор клавиш»).
            let mut hero = vec![
                ("ЛКМ".to_owned(), "выбрать героя на карте"),
                ("ПКМ".to_owned(), "идти в точку"),
                ("Shift+ПКМ".to_owned(), "добавить в очередь"),
            ];
            hero.extend(
                [
                    ("CommandButton00", "способность 1"),
                    ("CommandButton01", "способность 2"),
                    ("CommandButton02", "способность 3"),
                    ("CommandButton03", "героическая способность"),
                    ("CommandButton05", "особенность"),
                    ("CommandButton04", "транспорт"),
                    ("CommandButton11", "стоп"),
                    ("TankFieldCancel", "отменить выбор цели"),
                    ("QuickHeroTalentTreeSelection", "выбор таланта (удерживать)"),
                    ("HeroTalentTreeSelection", "окно талантов"),
                ]
                .into_iter()
                .map(|(name, action)| (crate::engine_keys::label_of(name), action))
                .filter(|(keys, _)| !keys.is_empty()),
            );
            ui.columns(2, |columns| {
                group(
                    &mut columns[0],
                    "Герой",
                    &hero.iter().map(|(keys, action)| (keys.as_str(), *action)).collect::<Vec<_>>(),
                );
                group(
                    &mut columns[0],
                    "Реплей",
                    &[
                        ("Пробел", "пуск / пауза"),
                        ("Home", "в начало"),
                        ("1+…+7", "инструменты плана"),
                        ("ЛКМ", "выбрать героя, потянуть — рамка"),
                        ("Shift+ЛКМ", "добавить к выбранным"),
                        ("Ctrl+A", "выбрать всех рядом"),
                        ("Ctrl+C", "скопировать состояние боя"),
                        ("Ctrl+V", "запустить симуляцию"),
                        ("ПКМ", "меню выбранных, меню полосы времени"),
                    ],
                );
                group(
                    &mut columns[1],
                    "Камера",
                    &[
                        ("Колесо", "масштаб"),
                        ("СКМ", "сдвиг камеры"),
                        ("Shift+СКМ", "поворот камеры"),
                        ("Пробел", "камера к герою (удерживать)"),
                        ("Ctrl+1", "вписать карту"),
                        ("Ctrl+2", "вид сверху"),
                        ("Ctrl+3", "игровая камера"),
                        ("F5", "от третьего лица, от первого, назад"),
                        ("Ctrl+4", "камера героя"),
                        ("Ctrl+5", "свободная камера"),
                        ("Ctrl+6", "от третьего лица"),
                        ("Ctrl+7", "от первого лица"),
                        ("СКМ с героем", "повернуть голову"),
                    ],
                );
                group(
                    &mut columns[1],
                    "Приложение",
                    &[
                        ("Ctrl+K", "командная палитра"),
                        ("Ctrl+Z", "отменить"),
                        ("Ctrl+Y", "вернуть"),
                        ("Ctrl+[", "панель синих"),
                        ("Ctrl+]", "панель красных"),
                        ("Ctrl+,", "настройки"),
                        ("F1", "эта справка"),
                    ],
                );
            });
        });
    kit::set_flag(context, id, open);
}

// ───────────────────────────── settings ─────────────────────────────


/// A non-interactive launch credit. It stays above the map and never takes input.
pub(crate) fn launch_credit(context: &egui::Context, app: &mut NativeApp) {
    if context.input(|i| i.viewport().minimized.unwrap_or(false)) { return; }
    let elapsed = app.credit_started.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32();
    if elapsed >= 6.0 { return; }
    let bounds = context.content_rect();
    let scale = ((bounds.width() - 24.0) / 416.0).clamp(0.55, 1.0);
    let at = Pos2::new(bounds.center().x, bounds.top() + (bounds.height() * 0.16).clamp(70.0, 144.0));
    let rect = Rect::from_center_size(at, Vec2::new(416.0, 108.0) * scale);
    let mut paint = context.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("launch credit")));
    paint.set_opacity(((6.0 - elapsed) / 0.4).clamp(0.0, 1.0));
    paint.rect_filled(rect.translate(Vec2::new(0.0, 4.0)), 14.0, Color32::from_black_alpha(54));
    paint.rect_filled(rect, 14.0, Color32::from_rgb(28, 24, 25));
    paint.rect_stroke(rect, 14.0, Stroke::new(1.0, Color32::from_rgb(88, 75, 76)), egui::StrokeKind::Inside);
    let left = rect.left() + 26.0 * scale;
    paint.rect_filled(Rect::from_min_size(rect.left_top() + Vec2::new(12.0, 20.0) * scale,
        Vec2::new(3.0, 68.0) * scale), 1.5, Color32::from_rgb(208, 58, 52));
    let row = |dy: f32, text: &str, size: f32, color: Color32| {
        paint.text(Pos2::new(left, at.y + dy * scale), Align2::LEFT_CENTER, text,
            egui::FontId::proportional(size * scale), color);
    };
    row(-26.0, "Tank Field by Onikri", 23.0, Color32::WHITE);
    row(3.0, "Copyright (c) 2026-2027 Onikri", 15.0, Color32::from_rgb(232, 224, 219));
    row(26.0, "https://github.com/Onikri/TankField", 14.0, Color32::from_rgb(212, 203, 198));
    context.request_repaint_after(std::time::Duration::from_millis(if elapsed > 5.5 { 16 } else { 100 }));
}

/// Keep both licenses accessible in the portable executable without external files.
fn project_license(ui: &mut egui::Ui) {
    let id = egui::Id::new("project license open");
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or_default());
    ui.add_space(12.0);
    if kit::button(ui, Some(icons::INFO), "О программе и лицензия", false).clicked() { open = true; }
    if open {
        kit::window(icons::INFO, "О программе", "license dialog")
            .open(&mut open).default_size([660.0, 500.0]).vscroll(true).show(ui.ctx(), |ui| {
                ui.heading("Tank Field by Onikri");
                ui.label("Alpha 7.2   ·   Copyright (c) 2026-2027 Onikri");
                ui.hyperlink("https://github.com/Onikri/TankField");
                ui.separator();
                ui.label("Исходный код Tank Field этой версии доступен по лицензии CPAL-1.0. Условия показа авторства указаны в разделе 14 и приложении B.");
                ui.hyperlink_to("Исходный код Alpha 7.2", "https://github.com/Onikri/TankField/tree/v0.1.0-alpha.7.2");
                ui.label("Сторонние компоненты сохраняют свои лицензии. Права на материалы Blizzard не предоставляются.");
                ui.collapsing("CascLib", |ui| { ui.label(include_str!("../../../tools/community/CascLib-LICENSE.txt")); });
                ui.separator();
                ui.label(egui::RichText::new(include_str!("../../../tools/community/CPAL-1.0.txt")).size(14.0));
            });
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, open));
}

pub fn settings_workspace(context: &egui::Context, app: &mut NativeApp) {
    let before = (
        app.render_backend_preference,
        app.performance_preset,
        app.show_fps,
        app.render_shadows,
        app.render_effects,
    );
    let controls_before = (app.hold_right_mouse_move, app.center_camera_while_space);
    let p = palette_of(app);
    const SECTIONS: [(&str, &str); 6] = [
        (icons::PAINT_BRUSH, "Внешний вид"),
        (icons::MONITOR, "Графика"),
        (icons::GAUGE, "Производительность"),
        (icons::MOUSE, "Управление"),
        (icons::KEYBOARD, "Клавиши героя"),
        (icons::SPEAKER_HIGH, "Звук"),
    ];
    let scroll_id = egui::Id::new(SETTINGS_SCROLL_ID);
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(p.base)
                .inner_margin(egui::Margin { left: 6, right: 10, top: 0, bottom: 8 }),
        )
        .show(context, |ui| {
            let mut scroll_to = context.data(|data| data.get_temp::<usize>(scroll_id));
            ui.horizontal_top(|ui| {
                // Category list (Win11 Settings navigation pane).
                ui.vertical(|ui| {
                    ui.set_width(230.0);
                    ui.add_space(10.0);
                    ui.label(kit::semibold("Настройки", 28.0).color(p.text));
                    ui.add_space(14.0);
                    for (index, (icon, title)) in SECTIONS.iter().enumerate() {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(220.0, 36.0), Sense::click());
                        let hover = context.animate_bool_with_time(
                            response.id.with("hover"),
                            response.hovered(),
                            0.12,
                        );
                        let active = context
                            .data(|data| data.get_temp::<usize>(scroll_id.with("active")))
                            .unwrap_or(0)
                            == index;
                        ui.painter().rect_filled(
                            rect,
                            6.0,
                            if active {
                                p.control_hover
                            } else {
                                kit::mix(Color32::TRANSPARENT, p.control_hover, hover)
                            },
                        );
                        if active {
                            ui.painter().rect_filled(
                                Rect::from_center_size(
                                    Pos2::new(rect.left() + 1.5, rect.center().y),
                                    Vec2::new(3.0, 16.0),
                                ),
                                1.5,
                                p.accent,
                            );
                        }
                        ui.painter().text(
                            Pos2::new(rect.left() + 16.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            *icon,
                            egui::FontId::proportional(16.0),
                            p.text_secondary,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 42.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            *title,
                            egui::FontId::proportional(14.0),
                            p.text,
                        );
                        if response.clicked() {
                            context.data_mut(|data| {
                                data.insert_temp(scroll_id, index);
                                data.insert_temp(scroll_id.with("active"), index);
                            });
                        }
                    }
                    project_license(ui);
                    crate::diagnostics::panel(ui);
                });
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| { ui.vertical(|ui| {
                        ui.set_max_width(900.0);
                        let mut header = |ui: &mut egui::Ui, index: usize| {
                            ui.add_space(if index == 0 { 18.0 } else { 22.0 });
                            let response = ui.label(
                                kit::semibold(SECTIONS[index].1, 20.0).color(p.text),
                            );
                            ui.add_space(6.0);
                            if scroll_to == Some(index) {
                                response.scroll_to_me(Some(Align::TOP));
                                scroll_to = None;
                                context.data_mut(|data| data.remove::<usize>(scroll_id));
                            }
                        };
                        header(ui, 0);
                        kit::settings_card(
                            ui,
                            icons::PAINT_BRUSH,
                            "Тема приложения",
                            "Цвет панелей и меню",
                            |ui| {
                                let mut selected = app.theme;
                                if kit::segmented(
                                    ui,
                                    "settings-theme",
                                    &mut selected,
                                    &[(theme::Theme::Eclipse, "Затмение", None),
                                      (theme::Theme::Dark, "Тёмная", None),
                                      (theme::Theme::Light, "Светлая", None)],
                                ) && selected != app.theme
                                {
                                    set_theme(context, app, selected);
                                }
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::GAUGE,
                            "Счётчик FPS",
                            "Показывать частоту кадров в верхней панели",
                            |ui| {
                                kit::toggle_switch(ui, &mut app.show_fps);
                            },
                        );

                        header(ui, 1);
                        kit::settings_card(
                            ui,
                            icons::IMAGE,
                            "Качество текстур",
                            "Текстуры загружаются в нативном сжатом формате видеокарты",
                            |ui| {
                                ui.label(RichText::new("Оригинальные DDS / BC").color(p.text_secondary));
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::CUBE,
                            "Качество моделей",
                            "Скиннинг на GPU, ключи анимации готовятся параллельно",
                            |ui| {
                                ui.label(RichText::new("Оригинальная M3-геометрия").color(p.text_secondary));
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::SUN,
                            "Динамические тени",
                            "Карта теней 2048×2048 с кэшем статической геометрии",
                            |ui| {
                                kit::toggle_switch(ui, &mut app.render_shadows);
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::SPARKLE,
                            "Эффекты и частицы",
                            "Авторские M3-частицы, ленты, дым и облака",
                            |ui| {
                                kit::toggle_switch(ui, &mut app.render_effects);
                            },
                        );

                        header(ui, 2);
                        kit::settings_card(
                            ui,
                            icons::TIMER,
                            "Частота кадров",
                            "Ограничение кадров не меняет качество ассетов или анимаций",
                            |ui| {
                                egui::ComboBox::from_id_salt("settings_frame_rate")
                                    .width(220.0)
                                    .selected_text(app.performance_preset.label())
                                    .show_ui(ui, |ui| {
                                        for preset in [
                                            PerformancePreset::Adaptive,
                                            PerformancePreset::Efficient,
                                            PerformancePreset::Smooth,
                                            PerformancePreset::Fast,
                                            PerformancePreset::Uncapped,
                                        ] {
                                            ui.selectable_value(
                                                &mut app.performance_preset,
                                                preset,
                                                preset.label(),
                                            );
                                        }
                                    });
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::MONITOR,
                            "Активный рендерер",
                            "Вывод кадров движка HotS",
                            |ui| {
                                ui.label(RichText::new(&app.active_render_backend).color(p.text_secondary));
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::GAUGE,
                            "Текущая частота",
                            "Сглаженное значение за последние полсекунды",
                            |ui| {
                                ui.label(
                                    kit::semibold(format!("{:.1} FPS", app.measured_fps), 14.0)
                                        .color(p.text),
                                );
                            },
                        );

                        header(ui, 3);
                        let keys_card = |ui: &mut egui::Ui, icon: &str, title: &str, description: &str, combo: &str| {
                            kit::settings_card(ui, icon, title, description, |ui| {
                                for key in combo.split('+').rev() {
                                    kit::keycap(ui, key);
                                }
                            });
                        };
                        keys_card(ui, icons::MOUSE, "Умная команда / движение", "Нажатие задаёт цель движения выбранному герою", "ПКМ");
                        kit::settings_card(
                            ui,
                            icons::PATH,
                            "Движение при удержании ПКМ",
                            "Пока ПКМ удерживается, цель движения следует за курсором",
                            |ui| {
                                kit::toggle_switch(ui, &mut app.hold_right_mouse_move);
                            },
                        );
                        keys_card(ui, icons::LIST_PLUS, "Очередь команд", "QueueCommand=Shift из retail default и профиля StormHotkeys", "Shift+ПКМ");
                        keys_card(ui, icons::CAMERA_ROTATE, "Поворот свободной камеры", "Отдельно от умных команд правой кнопкой мыши", "Shift+СКМ");
                        keys_card(ui, icons::ARROWS_OUT_CARDINAL, "Перемещение камеры", "Сдвигает точку обзора без игровой команды", "СКМ");
                        kit::settings_card(
                            ui,
                            icons::USER_FOCUS,
                            "Следовать за героем при удержании клавиши",
                            "Короткое нажатие центрирует камеру. Клавишу можно выбрать в разделе управления.",
                            |ui| {
                                kit::toggle_switch(ui, &mut app.center_camera_while_space);
                            },
                        );
                        kit::settings_card(
                            ui,
                            icons::GAME_CONTROLLER,
                            "Игровая камера",
                            "Точные параметры CCamera BlizzardAllStars из Base97771 CameraData",
                            |ui| {
                                ui.label(
                                    RichText::new("FOV 37,5° · дистанция 30 · наклон 54°")
                                        .color(p.text_secondary),
                                );
                            },
                        );
                        ui.add_space(18.0);
                        if kit::button(
                            ui,
                            Some(icons::ARROW_COUNTER_CLOCKWISE),
                            "Сбросить настройки графики",
                            false,
                        )
                        .clicked()
                        {
                            app.render_backend_preference = RenderBackendPreference::Auto;
                            app.performance_preset = PerformancePreset::Adaptive;
                            app.show_fps = true;
                            app.render_shadows = true;
                            app.render_effects = true;
                        }
                        header(ui, 4);
                        crate::engine_keys::page(ui, app);
                        header(ui, 5);
                        crate::engine_sound::page(ui);
                        ui.add_space(28.0);
                    }); });
            });
        });
    let after = (
        app.render_backend_preference,
        app.performance_preset,
        app.show_fps,
        app.render_shadows,
        app.render_effects,
    );
    if before != after {
        save_graphics(app);
    }
    let controls_after = (app.hold_right_mouse_move, app.center_camera_while_space);
    if controls_before != controls_after {
        save_control_preferences(app.hold_right_mouse_move, app.center_camera_while_space);
    }
}

/// Desktop shows FPS in the top bar; Android keeps a floating counter.
pub fn fps_overlay(context: &egui::Context, app: &NativeApp) {
    if !app.show_fps || cfg!(not(target_os = "android")) {
        return;
    }
    let p = palette_of(app);
    let color = if app.measured_fps >= 55.0 {
        p.success
    } else if app.measured_fps >= 28.0 {
        p.warning
    } else {
        p.danger
    };
    egui::Area::new(egui::Id::new("runtime_fps_counter"))
        .order(egui::Order::Foreground)
        .anchor(Align2::RIGHT_TOP, Vec2::new(-14.0, 14.0))
        .interactable(false)
        .show(context, |ui| {
            kit::acrylic_frame(&p)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("{:.0} FPS", app.measured_fps))
                            .family(theme::semibold())
                            .color(color),
                    );
                });
        });
}

// ───────────────────────────── team panels ─────────────────────────────

pub fn team_panels(context: &egui::Context, app: &mut NativeApp) {
    #[cfg(all(windows, feature = "engine"))]
    if crate::map_editor::screen_is_its(app) {
        crate::map_editor::panels(context, app);
        return;
    }
    team_panel(context, app, true);
    team_panel(context, app, false);
}

fn team_panel(context: &egui::Context, app: &mut NativeApp, blue: bool) {
    let p = palette_of(app);
    let open = if blue {
        app.left_panel_open
    } else {
        app.right_panel_open
    };
    let side = if blue { "blue_team" } else { "red_team" };
    let t = context.animate_bool_with_time(egui::Id::new(side).with("open"), open, 0.18);
    let width = egui::lerp(64.0..=262.0, t);
    let panel = if blue {
        egui::SidePanel::left(side)
    } else {
        egui::SidePanel::right(side)
    };
    let margin = if blue {
        egui::Margin { left: 0, right: 0, top: 0, bottom: 6 }
    } else {
        egui::Margin { left: 0, right: 8, top: 0, bottom: 6 }
    };
    panel
        .exact_width(width)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.base).inner_margin(margin))
        .show(context, |ui| {
            kit::layer_frame(&p)
                .inner_margin(egui::Margin::same(if t > 0.55 { 10 } else { 6 }))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if t > 0.55 {
                        team_panel_expanded(ui, app, blue);
                    } else {
                        team_panel_collapsed(ui, app, blue);
                    }
                });
        });
}

fn team_vision_toggle(ui: &mut egui::Ui, app: &mut NativeApp, blue: bool) {
    let team = if blue {
        hots_replay_core::TEAM_BLUE
    } else {
        hots_replay_core::TEAM_RED
    };
    let active = fog_state(app) == Some(team);
    if kit::icon_button_sized(
        ui,
        if active { icons::EYE } else { icons::EYE_CLOSED },
        30.0,
        active,
        true,
        "Смотреть глазами команды",
        None,
        Some("Включает туман войны с точки зрения этой команды."),
    )
    .clicked()
    {
        set_fog(app, if active { None } else { Some(team) });
    }
}

fn team_panel_expanded(ui: &mut egui::Ui, app: &mut NativeApp, blue: bool) {
    let p = palette_of(app);
    let accent = team_color(&p, blue);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 20.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.5, accent);
        ui.label(
            kit::semibold(if blue { "Синяя команда" } else { "Красная команда" }, 15.0)
                .color(p.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if kit::icon_button_sized(
                ui,
                if blue { icons::CARET_DOUBLE_LEFT } else { icons::CARET_DOUBLE_RIGHT },
                30.0,
                false,
                true,
                "Свернуть панель",
                Some(if blue { "Ctrl+[" } else { "Ctrl+]" }),
                None,
            )
            .clicked()
            {
                if blue {
                    app.left_panel_open = false;
                } else {
                    app.right_panel_open = false;
                }
            }
            team_vision_toggle(ui, app, blue);
        });
    });
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    let engine_draws = app.engine_draws();
    for slot in 0..5 {
        hero_row(ui, app, blue, slot);
    }
    #[cfg(all(windows, feature = "engine"))]
    if let Some(engine) = app.engine.as_mut().filter(|_| engine_draws) {
        crate::ar::hide::back(ui, engine, false);
    }
    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
        ui.label(
            RichText::new("Двойной щелчок — камера к герою")
                .size(11.5)
                .color(p.text_tertiary),
        );
    });
}

fn team_panel_collapsed(ui: &mut egui::Ui, app: &mut NativeApp, blue: bool) {
    let p = palette_of(app);
    let accent = team_color(&p, blue);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if kit::icon_button_sized(
            ui,
            if blue { icons::CARET_DOUBLE_RIGHT } else { icons::CARET_DOUBLE_LEFT },
            30.0,
            false,
            true,
            if blue {
                "Развернуть синюю команду"
            } else {
                "Развернуть красную команду"
            },
            Some(if blue { "Ctrl+[" } else { "Ctrl+]" }),
            None,
        )
        .clicked()
        {
            if blue {
                app.left_panel_open = true;
            } else {
                app.right_panel_open = true;
            }
        }
        let (bar, _) = ui.allocate_exact_size(Vec2::new(24.0, 6.0), Sense::hover());
        ui.painter().rect_filled(
            Rect::from_center_size(bar.center(), Vec2::new(18.0, 3.0)),
            1.5,
            accent,
        );
        let engine_draws = app.engine_draws();
        for slot in 0..5 {
            let hero_index = roster_hero(app, blue, slot);
            let selected = app.selected_unit == Some((blue, slot));
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
            let painter = ui.painter();
            painter.circle_filled(rect.center(), 19.0, p.layer_raised);
            if let Some(texture) = app.hero_portraits.get(hero_index).and_then(Option::as_ref) {
                egui::Image::from_texture((texture.id(), Vec2::splat(34.0)))
                    .corner_radius(17.0)
                    .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(34.0)));
            } else {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    icons::PLUS,
                    egui::FontId::proportional(14.0),
                    p.text_tertiary,
                );
            }
            ui.painter().circle_stroke(
                rect.center(),
                18.5,
                Stroke::new(
                    if selected { 2.5 } else { 1.5 },
                    if selected { p.accent } else { kit::with_alpha(accent, 0.8) },
                ),
            );
            let (name, role) = slot_name_role(app, blue, slot);
            let response = kit::tip(response, &name, None, (!role.is_empty()).then_some(role));
            if response.double_clicked() {
                select_slot(app, blue, slot, true);
            } else if response.clicked() {
                select_slot(app, blue, slot, false);
            }
            let player = slot as u8 + if blue { 1 } else { 6 };
            #[cfg(all(windows, feature = "engine"))]
            if let Some(engine) = app.engine.as_mut().filter(|engine| engine_draws && crate::engine_ui::hero_of_player(engine, player).is_some()) {
                if engine.ar.hidden.hero(player) {
                    crate::ar::hide::veil(ui, Rect::from_center_size(rect.center(), Vec2::splat(36.0)), 18.0);
                }
                crate::cooldowns::on_the_face(ui.painter(), engine, player, rect);
                let (row, _) = ui.allocate_exact_size(Vec2::new(46.0, 20.0), Sense::hover());
                let [eye, effects] = [-12.0, 12.0].map(|x| Rect::from_center_size(row.center() + Vec2::new(x, -2.0), Vec2::splat(21.0)));
                crate::ar::hide::switches(ui, engine, player, eye, effects);
            }
        }
        #[cfg(all(windows, feature = "engine"))]
        if let Some(engine) = app.engine.as_mut().filter(|_| engine_draws) {
            crate::ar::hide::back(ui, engine, true);
        }
    });
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        team_vision_toggle(ui, app, blue);
    });
}

fn hero_row(ui: &mut egui::Ui, app: &mut NativeApp, blue: bool, slot: usize) {
    let p = palette_of(app);
    let accent = team_color(&p, blue);
    let hero_index = roster_hero(app, blue, slot);
    let (name, role) = slot_name_role(app, blue, slot);
    let selected = app.selected_unit == Some((blue, slot));
    let width = ui.available_width();
    let (rect, row) = ui.allocate_exact_size(Vec2::new(width, 54.0), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(row.id.with("hover"), row.hovered(), 0.12);
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        6.0,
        if selected {
            p.accent_soft
        } else {
            kit::mix(Color32::TRANSPARENT, p.control_hover, hover)
        },
    );
    if selected {
        painter.rect_filled(
            Rect::from_center_size(
                Pos2::new(rect.left() + 1.5, rect.center().y),
                Vec2::new(3.0, 22.0),
            ),
            1.5,
            p.accent,
        );
    }
    // Retail party-frame banner (top-bar hero art), team-coloured underline.
    let banner = Rect::from_min_size(
        rect.left_top() + Vec2::new(8.0, 8.0),
        Vec2::new(78.0, 34.0),
    );
    let banner_texture = (hero_index != 0)
        .then(|| party_frame_texture(ui.ctx(), app, hero_index))
        .flatten();
    let engine_draws = app.engine_draws();
    let banner_texture = if engine_draws { crate::engine_ui::picture(ui.ctx(), app, slot as u32 + if blue { 1 } else { 6 }, true) } else { banner_texture };
    let engine_has_one = banner_texture.is_some() && engine_draws;
    if let Some(texture) = banner_texture {
        egui::Image::from_texture((texture, banner.size()))
            .corner_radius(4.0)
            .paint_at(ui, banner);
    } else {
        painter.rect_filled(banner, 4.0, p.layer_raised);
        if let Some(texture) = app.hero_portraits.get(hero_index).and_then(Option::as_ref) {
            let face = Rect::from_center_size(banner.center(), Vec2::splat(32.0));
            egui::Image::from_texture((texture.id(), face.size()))
                .corner_radius(16.0)
                .paint_at(ui, face);
        } else {
            painter.text(
                banner.center(),
                Align2::CENTER_CENTER,
                icons::PLUS,
                egui::FontId::proportional(16.0),
                p.text_tertiary,
            );
        }
    }
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(banner.left(), banner.bottom() + 2.0),
            Vec2::new(banner.width(), 3.0),
        ),
        1.5,
        accent,
    );
    // Live health under the hero banner.
    let unit_id = if blue { slot as u32 + 1 } else { slot as u32 + 6 };
    let life = crate::engine_ui::life(app, unit_id);
    if let Some([current, maximum]) = life {
        let fraction = if maximum > 0.0 {
            (current / maximum).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let track = Rect::from_min_size(
            Pos2::new(banner.left(), banner.bottom() + 2.0),
            Vec2::new(banner.width(), 3.0),
        );
        painter.rect_filled(
            Rect::from_min_max(
                track.min,
                Pos2::new(track.left() + track.width() * fraction, track.bottom()),
            ),
            1.5,
            kit::mix(accent, p.success, 0.65),
        );
    }
    // the switches of who is seen, at the end of the row; a hero that is dead or not there yet keeps his
    let can_hide = engine_draws && engine_has_one;
    // a replay's heroes are what they were in the match: their rows have no buttons to change them
    let picks = !engine_draws || crate::engine_ui::may_pick(app);
    #[cfg(all(windows, feature = "engine"))]
    if let Some(engine) = app.engine.as_mut().filter(|_| can_hide) {
        let player = unit_id as u8;
        if engine.ar.hidden.hero(player) {
            crate::ar::hide::veil(ui, banner, 4.0);
        }
        let [eye, effects] = crate::ar::hide::places(rect);
        crate::ar::hide::switches(ui, engine, player, eye, effects);
        // a camera of his own, beside the eye: as long as it is on, or the pointer is over the row
        if !picks && (crate::eyes::has(engine, player) || ui.rect_contains_pointer(rect)) {
            crate::eyes::switch(ui, engine, player, eye.translate(Vec2::new(-24.0, 0.0)));
        }
    }
    let switches = if can_hide { 28.0 } else { 0.0 };
    let text_left = banner.right() + 10.0;
    let popup_id = egui::Id::new(("hero-picker", blue, slot));
    let picker_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    // not `row.hovered()`: over one of its buttons the row is not
    let buttons_seen = ui.rect_contains_pointer(rect) || selected || picker_open || hero_index == 0;
    let camera = if can_hide && !picks && ui.rect_contains_pointer(rect) { 24.0 } else { 0.0 };
    let buttons = if !buttons_seen || !picks { 8.0 } else if engine_draws && hero_index != 0 { 68.0 } else { 38.0 } + switches + camera;
    kit::line(
        &painter,
        Pos2::new(text_left, rect.top() + 18.0),
        name.as_ref(),
        egui::FontId::new(14.0, theme::semibold()),
        if hero_index == 0 && !engine_has_one { p.text_tertiary } else { p.text },
        rect.right() - buttons - text_left,
    );
    // a nick and a hero do not always fit
    let whole = painter.layout_no_wrap(name.clone(), egui::FontId::new(14.0, theme::semibold()), p.text).size().x;
    let row = if whole > rect.right() - buttons - text_left { kit::tip(row, &name, None, None) } else { row };
    // with the engine's match the row has what the hero can press now in the place of his role
    #[allow(unused_mut)]
    let mut has_cooldowns = false;
    #[cfg(all(windows, feature = "engine"))]
    if let Some(engine) = app.engine.as_ref().filter(|_| can_hide) {
        has_cooldowns = crate::cooldowns::in_the_list(&painter, engine, unit_id as u8, Pos2::new(text_left, rect.top() + 28.0), rect.right() - 6.0 - switches - if buttons_seen && crate::engine_ui::may_pick(app) { 62.0 } else { 0.0 } - text_left);
    }
    if !has_cooldowns { painter.text(
        Pos2::new(text_left, rect.top() + 36.0),
        Align2::LEFT_CENTER,
        if role.is_empty() && crate::engine_ui::IS_BUILT_IN { "Выбрать героя".to_owned() } else if role.is_empty() { format!("Нажмите {}, чтобы выбрать", icons::ARROWS_LEFT_RIGHT) } else { role.to_owned() },
        egui::FontId::proportional(12.0),
        p.text_secondary,
    ); }
    if row.double_clicked() {
        select_slot(app, blue, slot, true);
    } else if row.clicked() {
        select_slot(app, blue, slot, false);
    }
    let swap_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 20.0 - switches, rect.center().y),
        Vec2::splat(30.0),
    );
    if !crate::engine_ui::may_pick(app) { return; }
    if !buttons_seen {
        return;
    }
    // the hero whose skins the popup shows; 0: it shows the heroes
    let skins_id = popup_id.with("skins");
    let mut skins_of = ui.ctx().data(|data| data.get_temp::<usize>(skins_id)).unwrap_or(0);
    let mut swap_ui = ui.new_child(egui::UiBuilder::new().global_scope(true).id(popup_id.with("swap")).max_rect(swap_rect));
    let swap = kit::icon_button_sized(
        &mut swap_ui,
        icons::ARROWS_LEFT_RIGHT,
        30.0,
        picker_open,
        true,
        "Сменить героя",
        None,
        Some("Поиск по имени или роли"),
    );
    if swap.clicked() {
        kit::set_flag(ui.ctx(), popup_id.with("focus"), true);
        skins_of = 0;
    }
    if app.engine_draws() && hero_index != 0 {
        let mut skin_ui = ui.new_child(egui::UiBuilder::new().global_scope(true).id(popup_id.with("skin")).max_rect(swap_rect.translate(Vec2::new(-30.0, 0.0))));
        let is_open = picker_open && skins_of != 0;
        if kit::icon_button_sized(&mut skin_ui, icons::T_SHIRT, 30.0, is_open, true, "Сменить облик", None, Some("Облики героя и их расцветки")).clicked() {
            if is_open {
                egui::Popup::close_id(ui.ctx(), popup_id);
            } else {
                skins_of = hero_index;
                egui::Popup::open_id(ui.ctx(), popup_id);
            }
        }
    }
    let previous_hero = hero_index;
    let mut picked = None;
    egui::Popup::from_toggle_button_response(&swap)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(if blue {
            egui::RectAlign::RIGHT_START
        } else {
            egui::RectAlign::LEFT_START
        })
        .gap(8.0)
        .width(280.0)
        .show(|ui| {
            // the popup keeps the size of what it showed before: the skins and the heroes ask for their own
            ui.set_width(if skins_of != 0 { 330.0 } else { 280.0 });
            if skins_of != 0 {
                if crate::engine_ui::skins(ui, app, unit_id, skins_of) {
                    skins_of = 0;
                }
                return;
            }
            let query_id = popup_id.with("query");
            let mut query = ui
                .ctx()
                .data(|data| data.get_temp::<String>(query_id))
                .unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::MAGNIFYING_GLASS).color(p.text_tertiary));
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .hint_text("Найти героя")
                        .desired_width(f32::INFINITY),
                );
                if kit::flag(ui.ctx(), popup_id.with("focus")) {
                    edit.request_focus();
                    kit::set_flag(ui.ctx(), popup_id.with("focus"), false);
                }
            });
            ui.add_space(4.0);
            let needle = query.to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .min_scrolled_height(360.0)
                .show(ui, |ui| {
                    if needle.is_empty()
                        && kit::menu_item(ui, icons::MINUS_CIRCLE, "Пустой слот", None, true)
                            .clicked()
                    {
                        picked = Some(0);
                    }
                    for (catalog_index, hero) in crate::hero_catalog::heroes().enumerate() {
                        let index = catalog_index + 1;
                        if !needle.is_empty()
                            && !hero.name.to_lowercase().contains(&needle)
                            && !hero.role.to_lowercase().contains(&needle)
                        {
                            continue;
                        }
                        let (row_rect, response) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 34.0),
                            Sense::click(),
                        );
                        let current = index == previous_hero;
                        if response.hovered() || current {
                            ui.painter().rect_filled(
                                row_rect,
                                5.0,
                                if current { p.accent_soft } else { p.control_hover },
                            );
                        }
                        let face = Rect::from_center_size(
                            Pos2::new(row_rect.left() + 20.0, row_rect.center().y),
                            Vec2::splat(26.0),
                        );
                        if let Some(texture) = app.hero_portraits.get(index).and_then(Option::as_ref) {
                            egui::Image::from_texture((texture.id(), face.size()))
                                .corner_radius(13.0)
                                .paint_at(ui, face);
                        }
                        ui.painter().text(
                            Pos2::new(row_rect.left() + 42.0, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            &hero.name,
                            egui::FontId::proportional(13.5),
                            p.text,
                        );
                        let to_skins = app.engine_draws().then(|| {
                            let spot = Rect::from_min_max(Pos2::new(row_rect.right() - 30.0, row_rect.top()), row_rect.max);
                            let button = ui.interact(spot, response.id.with("skins"), Sense::click());
                            let color = if button.hovered() { p.text } else { p.text_tertiary };
                            ui.painter().text(spot.center(), Align2::CENTER_CENTER, icons::T_SHIRT, egui::FontId::proportional(15.0), color);
                            kit::tip(button, "Выбрать облик", None, None)
                        });
                        ui.painter().text(
                            Pos2::new(row_rect.right() - if to_skins.is_some() { 32.0 } else { 8.0 }, row_rect.center().y),
                            Align2::RIGHT_CENTER,
                            &hero.role,
                            egui::FontId::proportional(12.0),
                            p.text_tertiary,
                        );
                        if to_skins.is_some_and(|button| button.clicked()) {
                            skins_of = index;
                        }
                        if response.clicked() {
                            picked = Some(index);
                        }
                    }
                });
            ui.ctx().data_mut(|data| data.insert_temp(query_id, query));
            if picked.is_some() {
                ui.ctx().data_mut(|data| data.remove::<String>(query_id));
                ui.close();
            }
        });
    ui.ctx().data_mut(|data| data.insert_temp(skins_id, skins_of));
    if let Some(index) = picked {
        if app.engine_draws() {
            if index != previous_hero {
                crate::engine_ui::pick_hero(app, unit_id, index);
            }
        }
        select_slot(app, blue, slot, false);
    }
}

// ───────────────────────── bottom HUD / timeline ─────────────────────────

pub fn timeline(context: &egui::Context, app: &mut NativeApp) {
    let p = palette_of(app);
    egui::TopBottomPanel::bottom("timeline")
        .exact_height(crate::engine_ui::console_height(app))
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(p.base)
                .inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 8 }),
        )
        .show(context, |ui| {
            crate::engine_ui::console(ui, app);
        });
    replay_list(context, app);
}

/// The list of replays, as long as it is wanted.
pub(crate) fn replay_list(context: &egui::Context, app: &mut NativeApp) {
    if app.replay_list_open {
        replay_list_window(context, app);
    }
}

/// The user's replays; the engine opens those of its own build.
fn replay_list_window(context: &egui::Context, app: &mut NativeApp) {
    let p = palette_of(app);
    let own_start = app.engine_draws();
    let mut begin = false;
    let list = app.replays.get_or_insert_with(ReplayList::read);
    let mut chosen = None;
    let mut open = true;
    kit::window(egui_phosphor::regular::FILM_STRIP, "Реплеи", "replay-list")
        .open(&mut open)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, -40.0))
        .fixed_size(Vec2::new(620.0, 440.0))
        .show(context, |ui| {
            if let Some(error) = &list.error {
                ui.label(RichText::new(error).color(p.team_red));
            }
            let playable = list.entries.iter().filter(|entry| entry.playable).count();
            ui.label(
                RichText::new(if list.is_reading() {
                    "Читаю список…".to_owned()
                } else {
                    format!("Доступно реплеев: {playable} из {}", list.entries.len())
                })
                .size(12.0)
                .color(p.text_secondary),
            );
            if own_start && kit::button(ui, Some(icons::GAME_CONTROLLER), "Песочница без реплея", false).clicked() {
                begin = true;
            }
            ui.add_space(6.0);
            let sought = egui::Id::new("replay list search");
            let mut needle: String = ui.data_mut(|data| data.get_temp(sought)).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut needle).hint_text(format!("{}  Ник, герой, карта или дата", icons::MAGNIFYING_GLASS)).desired_width(300.0).margin(Vec2::new(10.0, 6.0)));
            let words = needle.trim().to_lowercase();
            ui.data_mut(|data| data.insert_temp(sought, needle));
            ui.add_space(4.0);
            let has = |entry: &crate::replay_session::ReplayEntry| {
                let is = |text: &str| text.to_lowercase().contains(&words);
                words.is_empty() || is(&entry.name) || entry.card.as_ref().is_some_and(|card| card.players.iter().any(|player| is(player.battle_tag.as_deref().unwrap_or(&player.nick)) || is(&player.hero)))
            };
            let entries = list.entries.iter().filter(|entry| entry.playable && has(entry)).collect::<Vec<_>>();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 48.0, entries.len(), |ui, rows| {
                for entry in &entries[rows] {
                    let minutes = entry.loops / 16 / 60;
                    let seconds = entry.loops / 16 % 60;
                    let detail = format!("{minutes}:{seconds:02}");
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 5.0, p.control_hover);
                    }
                    ui.painter().text(
                        rect.left_top() + Vec2::new(10.0, 13.0),
                        Align2::LEFT_CENTER,
                        &entry.name,
                        egui::FontId::proportional(14.0),
                        p.text,
                    );
                    // who played: the blue ones on the left, the red ones on the right
                    for side in 0..2u8 {
                        let Some(card) = &entry.card else { break };
                        let names: Vec<&str> = card.players.iter().filter(|player| player.side == side).map(|player| if player.ai { "ИИ" } else { player.nick.as_str() }).collect();
                        let half = rect.width() / 2.0;
                        let mut job = egui::text::LayoutJob::simple_singleline(names.join(", "), egui::FontId::proportional(11.5), if side == 0 { p.team_blue } else { p.team_red });
                        job.wrap = egui::text::TextWrapping::truncate_at_width(half - 18.0);
                        let galley = ui.painter().layout_job(job);
                        ui.painter().galley(rect.left_top() + Vec2::new(10.0 + half * f32::from(side), 25.0), galley, p.text);
                    }
                    ui.painter().text(
                        rect.right_top() + Vec2::new(-10.0, 13.0),
                        Align2::RIGHT_CENTER,
                        detail,
                        egui::FontId::proportional(12.0),
                        p.text_secondary,
                    );
                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        chosen = Some(entry.path.clone());
                    }
                }
            });
        });
    if begin {
        crate::engine_ui::open_start(app);
        app.replay_list_open = false;
    } else if let Some(path) = chosen {
        app.open_replay(&path);
    } else if !open {
        app.replay_list_open = false;
    }
}

pub fn workspace(context: &egui::Context, app: &mut NativeApp) {
    let chrome = palette_of(app);
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(chrome.base)
                .inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 6 }),
        )
        .show(context, |ui| {
            let available = ui.available_size();
            let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
            ui.painter().rect_filled(rect, 0.0, chrome.viewport);
            if app.engine.is_some() {
                crate::engine_ui::workspace(ui, rect, &response, app);
            } else if let Some(error) = &app.engine_error {
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, error, egui::FontId::proportional(16.0), chrome.team_red);
            }
        });
}


pub(crate) fn camera_controls(ui: &mut egui::Ui, rect: Rect, app: &mut NativeApp) {
    let p = palette_of(app);
    // Keep camera controls in their own foreground area. The central viewport
    // has a full-size drag response, so plain `ui.put` controls underneath that
    // response never received pointer input.
    egui::Area::new(egui::Id::new("viewport_camera_controls"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(rect.right() - 54.0, rect.top() + 10.0))
        .show(ui.ctx(), |ui| {
            kit::acrylic_frame(&p).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.vertical(|ui| {
                    for mode in CAMERA_MODES {
                        let (icon, label, shortcut) = camera_mode_meta(mode);
                        if kit::icon_button(ui, icon, app.camera == mode, true, label, Some(shortcut))
                            .clicked()
                        {
                            app.set_camera_mode(mode);
                            ui.ctx().request_repaint();
                        }
                    }
                    let (line, _) = ui.allocate_exact_size(Vec2::new(32.0, 7.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(line.left() + 6.0, line.center().y),
                            Pos2::new(line.right() - 6.0, line.center().y),
                        ],
                        Stroke::new(1.0, p.stroke_strong),
                    );
                    if kit::icon_button(ui, icons::PLUS, false, true, "Приблизить", Some("Колесо"))
                        .clicked()
                    {
                        app.camera_zoom = (app.camera_zoom * 0.82).clamp(0.18, 4.0);
                        ui.ctx().request_repaint();
                    }
                    if kit::icon_button(ui, icons::MINUS, false, true, "Отдалить", Some("Колесо"))
                        .clicked()
                    {
                        app.camera_zoom = (app.camera_zoom * 1.22).clamp(0.18, 4.0);
                        ui.ctx().request_repaint();
                    }
                    #[cfg(all(windows, feature = "engine"))]
                    if let Some(engine) = app.engine.as_mut().filter(|engine| engine.stage == crate::engine_view::Stage::Running) {
                        crate::eyes::button(ui, engine);
                    }
                    crate::engine_ui::map_menu(ui, app);
                });
            });
        });
}

pub(crate) fn team_color(p: &theme::Palette, blue: bool) -> Color32 {
    if blue {
        p.team_blue
    } else {
        p.team_red
    }
}

fn format_time(seconds: f32) -> String {
    let total = seconds.max(0.0).round() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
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
