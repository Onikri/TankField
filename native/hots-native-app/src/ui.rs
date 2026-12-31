#[path = "ui_kit.rs"]
pub(crate) mod kit;

use crate::{
    save_control_preferences, save_graphics_preferences,
    scene::{AbilityCommandAvailability, AbilityCommandState},
    theme, CameraMode, NativeApp, PerformancePreset, RenderBackendPreference, Tool, Workspace,
};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};
use egui_phosphor::regular as icons;
use crate::replay_session::{ReplayList, Stage};
use hots_replay_core::AbilityTimingStage;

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
fn map_name(app: &NativeApp) -> String {
    if let Some(title) = app.engine.as_ref().filter(|_| app.engine_draws()).and_then(|engine| engine.map_title()) {
        return title;
    }
    let title = app.replay.as_ref().and_then(|replay| replay.playback.as_ref()).and_then(|playback| playback.map_title.clone());
    title.unwrap_or_else(|| MAPS[app.selected_map.min(MAPS.len() - 1)].0.to_owned())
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

fn native_cast_progress(ui: &mut egui::Ui, app: &mut NativeApp, progress: f32, text: String) {
    let progress = progress.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(160.0, 13.0), Sense::hover());
    let painter = ui.painter_at(rect);
    if let Some(background) = hud_texture_id(ui.ctx(), app, "cast-background") {
        painter.image(
            background,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.rect_filled(rect, 1.0, Color32::from_rgb(16, 19, 23));
    }
    if progress > 0.0 {
        let filled = Rect::from_min_max(
            rect.min + Vec2::splat(2.0),
            Pos2::new(rect.min.x + rect.width() * progress - 2.0, rect.max.y - 2.0),
        );
        if filled.width() > 0.0 {
            if let Some(texture) = hud_texture_id(ui.ctx(), app, "cast-fill") {
                painter.image(
                    texture,
                    filled,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(progress, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.rect_filled(filled, 0.0, Color32::from_rgb(202, 156, 62));
            }
        }
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(9.0),
        Color32::WHITE,
    );
}

// ───────────────────────────── chrome state ─────────────────────────────
// UI-only state lives in egui memory so `NativeApp` keeps its data model.

const PALETTE_ID: &str = "tf-command-palette";
const SHORTCUTS_ID: &str = "tf-shortcuts-open";
const SETTINGS_SCROLL_ID: &str = "tf-settings-scroll-to";
const HUD_WIDTH_ID: &str = "tf-hud-content-width";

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

const LAYERS: [(&str, &str); 8] = [
    (icons::CASTLE_TURRET, "Строения"),
    (icons::TREE, "Кусты"),
    (icons::FLAG, "Кемпы наёмников"),
    (icons::WAVES, "Волны миньонов"),
    (icons::CROWN, "Дары Ворона"),
    (icons::GRID_FOUR, "Координатная сетка"),
    (icons::BINOCULARS, "Обзор юнитов"),
    (icons::CROSSHAIR, "Области атаки"),
];

fn layer_flag(app: &mut NativeApp, index: usize) -> &mut bool {
    match index {
        0 => &mut app.show_structures,
        1 => &mut app.show_bushes,
        2 => &mut app.show_camps,
        3 => &mut app.show_waves,
        4 => &mut app.show_tributes,
        5 => &mut app.show_grid,
        6 => &mut app.show_vision,
        _ => &mut app.show_ranges,
    }
}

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
    if app.engine_draws() {
        return crate::engine_ui::roster(app, slot as u32 + if blue { 1 } else { 6 });
    }
    if blue {
        app.blue_roster[slot]
    } else {
        app.red_roster[slot]
    }
    .min(crate::hero_catalog::len() - 1)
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
    let replay = app.replay.as_ref().and_then(|replay| replay.playback.as_ref()).filter(|_| index == 0 && !app.engine_draws());
    match replay {
        Some(replay) => (replay.hero_names.get(&unit_id).cloned().unwrap_or_else(|| "Пустой слот".to_owned()), "Нет в каталоге клиента"),
        None => (name.to_owned(), role),
    }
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
    if let Some((pan, moving)) = app.scene.as_ref().and_then(|scene| {
        scene.hero_snapshot(unit_id).map(|hero| {
            (
                scene.camera_pan_for_map_position(hero.position),
                hero.moving,
            )
        })
    }) {
        app.camera_pan = pan;
        app.camera_zoom = app.camera_zoom.min(if moving { 0.36 } else { 0.28 });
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
        app.talent_panel_open = !app.talent_panel_open;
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
        if play {
            app.playing = !app.playing;
        }
        if home {
            app.timeline_seconds = 0.0;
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
                    (Workspace::Replay, icons::FILM_STRIP, "Реплей: план и временная шкала"),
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
        return;
    }
    let button = kit::tip(button, "Сменить карту", None, Some("13 полей битвы из установленной игры"));
    egui::Popup::menu(&button).width(280.0).show(|ui| {
        kit::menu_heading(ui, "Поле битвы");
        for (index, map) in MAPS.iter().enumerate() {
            let current = app.selected_map == index;
            if kit::menu_item(
                ui,
                if current { icons::CHECK } else { "" },
                map.0,
                None,
                true,
            )
            .clicked()
                && (!current || app.replay.is_some())
            {
                app.close_replay();
                app.selected_map = index;
                app.push_history();
            }
        }
    });
    if let Some(status) = app.scene_load_status.as_ref() {
        ui.add_space(6.0);
        ui.add(egui::Spinner::new().size(14.0).color(p.accent));
        ui.label(
            RichText::new(format!(
                "{} · {:.0}%",
                status.label,
                (status.progress * 100.0).clamp(0.0, 100.0)
            ))
            .size(12.0)
            .color(p.text_secondary),
        );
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
                } else {
                kit::menu_heading(ui, "Объекты карты");
                for index in 0..5 {
                    let (icon, label) = LAYERS[index];
                    kit::switch_row(ui, icon, label, layer_flag(app, index));
                }
                kit::menu_heading(ui, "Наложения");
                for index in 5..LAYERS.len() {
                    let (icon, label) = LAYERS[index];
                    kit::switch_row(ui, icon, label, layer_flag(app, index));
                }
                }
                kit::menu_heading(ui, "Панели");
                kit::switch_row(ui, icons::USERS, "Синяя команда", &mut app.left_panel_open);
                kit::switch_row(ui, icons::USERS, "Красная команда", &mut app.right_panel_open);
                // the program for other computers has nothing to draw with in its place
                if crate::engine_ui::IS_BUILT_IN && !crate::places::STANDALONE {
                    kit::switch_row(ui, icons::GAME_CONTROLLER, "Рисует движок игры", &mut app.engine_shown);
                }
            });
        // the engine has its own fog: these switches are of the client's scene
        if !app.engine_draws() {
        let mut fog = fog_state(app);
        if kit::segmented(
            ui,
            "fog-segmented",
            &mut fog,
            &[
                (None, "Выкл", None),
                (Some(hots_replay_core::TEAM_BLUE), "Синие", Some(p.team_blue)),
                (Some(hots_replay_core::TEAM_RED), "Красные", Some(p.team_red)),
            ],
        ) {
            set_fog(app, fog);
        }
        let fog_label = ui.label(
            RichText::new(format!("{}  Туман", if app.show_game_fog { icons::EYE } else { icons::EYE_SLASH }))
                .size(13.0)
                .color(p.text_secondary),
        );
        kit::tip(
            fog_label,
            "Туман войны",
            None,
            Some("Показывает карту так, как её видит выбранная команда."),
        );
        }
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
    Layer(usize),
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
    let layer_values = [
        app.show_structures,
        app.show_bushes,
        app.show_camps,
        app.show_waves,
        app.show_tributes,
        app.show_grid,
        app.show_vision,
        app.show_ranges,
    ];
    for (index, (icon, label)) in LAYERS.iter().enumerate() {
        push(
            icon,
            format!(
                "{} слой «{}»",
                if layer_values[index] { "Скрыть" } else { "Показать" },
                label
            ),
            "Слои",
            None,
            PaletteAction::Layer(index),
        );
    }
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
        PaletteAction::Workspace(workspace) => app.workspace = workspace,
        PaletteAction::Map(index) => {
            if app.selected_map != index {
                app.selected_map = index;
                app.push_history();
            }
        }
        PaletteAction::Camera(mode) => app.set_camera_mode(mode),
        PaletteAction::Fog(state) => set_fog(app, state),
        PaletteAction::Layer(index) => {
            let flag = layer_flag(app, index);
            *flag = !*flag;
        }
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
            app.talent_panel_open = true;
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
                            icons::CPU,
                            "Графический API",
                            "Vulkan и DirectX 12 — основные режимы; OpenGL — для совместимости",
                            |ui| {
                                egui::ComboBox::from_id_salt("settings_renderer")
                                    .width(220.0)
                                    .selected_text(app.render_backend_preference.label())
                                    .show_ui(ui, |ui| {
                                        for backend in [
                                            RenderBackendPreference::Auto,
                                            RenderBackendPreference::Vulkan,
                                            RenderBackendPreference::Dx12,
                                            RenderBackendPreference::Gl,
                                        ] {
                                            ui.selectable_value(
                                                &mut app.render_backend_preference,
                                                backend,
                                                backend.label(),
                                            );
                                        }
                                    });
                            },
                        );
                        if app.render_backend_preference != app.applied_backend_preference {
                            kit::info_bar(
                                ui,
                                p.warning,
                                icons::WARNING,
                                "Нужен перезапуск",
                                "Новый графический API включится после перезапуска Tank Field.",
                            );
                            ui.add_space(3.0);
                        }
                        kit::settings_card(
                            ui,
                            icons::MONITOR,
                            "Активный рендерер",
                            "Бэкенд wgpu, выбранный при запуске",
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
                            "Центрировать камеру удержанием пробела",
                            "Камера следует за выбранным героем, пока удерживается пробел",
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
    // Live health under the banner when the hero exists in the scene.
    let unit_id = if blue { slot as u32 + 1 } else { slot as u32 + 6 };
    let life = app
        .scene
        .as_ref()
        .and_then(|scene| scene.hero_snapshot(unit_id))
        .and_then(|hero| hero.life);
    let life = if app.engine_draws() { crate::engine_ui::life(app, unit_id) } else { life };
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
    // Swap control appears on hover / selection, or while this slot loads.
    let loading = app.hero_swap_slot == Some((blue, slot)) && app.scene_load_status.is_some();
    let swap_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 20.0 - switches, rect.center().y),
        Vec2::splat(30.0),
    );
    if loading {
        ui.put(
            swap_rect,
            egui::Spinner::new().size(16.0).color(p.accent),
        );
        return;
    }
    // a replay's heroes are what they were in the match
    if app.engine_draws() {
        if !crate::engine_ui::may_pick(app) {
            return;
        }
    } else if app.replay.as_ref().is_some_and(|replay| replay.playback.is_some()) {
        return;
    }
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
        } else if index != previous_hero {
            if blue {
                app.blue_roster[slot] = index;
            } else {
                app.red_roster[slot] = index;
            }
            // HeroMods carry the selected hero's CUnit/CActor/CModel and gameplay
            // overlays. Mark the scene stale so the next background load resolves
            // the newly selected retail package instead of leaving the old model.
            app.scene_requested_map = None;
            app.hero_swap_slot = Some((blue, slot));
        }
        select_slot(app, blue, slot, false);
    }
}

// ───────────────────────── bottom HUD / timeline ─────────────────────────

pub fn timeline(context: &egui::Context, app: &mut NativeApp) {
    let p = palette_of(app);
    let tactics = app.workspace == Workspace::Tactics;
    egui::TopBottomPanel::bottom("timeline")
        .exact_height(if app.engine_draws() { crate::engine_ui::console_height(app) } else if tactics { tactical_hud_height(app) } else { 104.0 })
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(p.base)
                .inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 8 }),
        )
        .show(context, |ui| {
            if app.engine_draws() {
                crate::engine_ui::console(ui, app);
            } else if tactics {
                tactical_console(ui, app);
            } else {
                replay_transport(ui, app);
            }
        });
    if tactics && app.talent_panel_open && !app.engine_draws() {
        tactical_talent_window(context, app);
    }
    replay_list(context, app);
}

/// The list of replays, as long as it is wanted.
pub(crate) fn replay_list(context: &egui::Context, app: &mut NativeApp) {
    let wanted = if app.engine_draws() { app.replay_list_open } else { app.workspace == Workspace::Replay && (app.replay_list_open || app.replay.is_none()) };
    if wanted {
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
                    format!("{playable} из {} записаны той же сборкой, что и движок клиента", list.entries.len())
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
                    let detail = format!("{minutes}:{seconds:02}{}", if entry.computed { "  рассчитан" } else { "" });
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
    } else if let Some(path) = chosen.as_ref().filter(|_| app.engine_draws()) {
        // the tactics workspace plays on the map of the replay with one's own orders, the other one shows the match
        crate::engine_ui::open(app, std::path::Path::new(path));
        app.replay_list_open = false;
    } else if let Some(path) = chosen {
        app.open_replay(&path);
    } else if !open {
        app.replay_list_open = false;
        if app.replay.is_none() && !app.engine_draws() {
            app.workspace = Workspace::Tactics;
        }
    }
}

fn replay_transport(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = palette_of(app);
    kit::layer_frame(&p)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (play_rect, play) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                let hover = ui.ctx().animate_bool_with_time(
                    play.id.with("hover"),
                    play.hovered(),
                    0.12,
                );
                ui.painter().circle_filled(
                    play_rect.center(),
                    18.0,
                    kit::mix(p.accent_fill, Color32::WHITE, hover * 0.12),
                );
                ui.painter().text(
                    play_rect.center(),
                    Align2::CENTER_CENTER,
                    if app.playing { icons::PAUSE } else { icons::PLAY },
                    egui::FontId::proportional(17.0),
                    p.on_accent,
                );
                if kit::tip(
                    play,
                    if app.playing { "Пауза" } else { "Воспроизвести" },
                    Some("Пробел"),
                    None,
                )
                .clicked()
                {
                    app.playing = !app.playing;
                }
                if kit::icon_button(ui, icons::SKIP_BACK, false, true, "В начало", Some("Home"))
                    .clicked()
                {
                    app.timeline_seconds = 0.0;
                }
                ui.add_space(4.0);
                ui.label(kit::semibold(format_time(app.timeline_seconds), 16.0).color(p.text));
                ui.label(
                    RichText::new(format!("/ {}", format_time(app.timeline_duration)))
                        .size(14.0)
                        .color(p.text_tertiary),
                );
                ui.add_space(10.0);
                let mut speed = app.playback_speed;
                if kit::segmented(
                    ui,
                    "playback-speed",
                    &mut speed,
                    &[
                        (0.25, "¼×", None),
                        (0.5, "½×", None),
                        (1.0, "1×", None),
                        (2.0, "2×", None),
                        (4.0, "4×", None),
                    ],
                ) {
                    app.playback_speed = speed;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if kit::button(ui, Some(icons::FOLDER_OPEN), "Открыть реплей", app.replay.is_none()).clicked() {
                        app.replay_list_open = true;
                    }
                    if let Some(replay) = &app.replay {
                        let percent = 100 * replay.computed() / replay.loops.max(1);
                        let (text, color) = match replay.stage {
                            Stage::Opening => ("Движок открывает реплей…".to_owned(), p.text_secondary),
                            Stage::Playing => (format!("Рассчитано {percent}%"), p.text_secondary),
                            Stage::Done => ("Матч рассчитан полностью".to_owned(), p.text_tertiary),
                            Stage::Failed => ("Не удалось открыть реплей".to_owned(), p.team_red),
                        };
                        let label = ui.label(RichText::new(text).size(12.0).color(color));
                        if let Some(error) = &replay.error {
                            label.on_hover_text(error);
                        }
                    }
                });
            });
            ui.add_space(6.0);
            timeline_scrubber(ui, app);
        });
}

fn timeline_scrubber(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = palette_of(app);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click_and_drag());
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 16.0, 6.0));
    let duration = app.timeline_duration.max(0.001);
    if response.is_pointer_button_down_on() || response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let fraction = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
            app.timeline_seconds = fraction * duration;
        }
    }
    let painter = ui.painter();
    painter.rect_filled(track, 3.0, p.control_hover);
    if let Some(replay) = &app.replay {
        let computed = replay.computed() as f32 / replay.loops.max(1) as f32;
        let end = track.left() + track.width() * computed.clamp(0.0, 1.0);
        painter.rect_filled(Rect::from_min_max(track.min, Pos2::new(end, track.max.y)), 3.0, p.text_tertiary);
    }
    let fraction = (app.timeline_seconds / duration).clamp(0.0, 1.0);
    let x = track.left() + track.width() * fraction;
    painter.rect_filled(
        Rect::from_min_max(track.min, Pos2::new(x, track.max.y)),
        3.0,
        p.accent,
    );
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered() || response.dragged(), 0.12);
    painter.circle(
        Pos2::new(x, track.center().y),
        6.0 + 2.0 * hover,
        Color32::WHITE,
        Stroke::new(2.0, p.accent),
    );
    if let Some(pointer) = response.hover_pos() {
        let fraction = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
        response.on_hover_text_at_pointer(format_time(fraction * duration));
    }
}

fn tactical_hud_height(app: &NativeApp) -> f32 {
    // Measured component budget of the retail-style console: hex portrait,
    // vitals and the command card. Cast progress and targeting are shown as
    // viewport overlays, so only the secondary resource row changes height.
    let snapshot = app.scene.as_ref().and_then(|scene| {
        app.selected_gameplay_unit_id()
            .and_then(|unit_id| scene.hero_snapshot(unit_id))
    });
    tactical_hud_height_for_rows(
        snapshot
            .as_ref()
            .is_some_and(|hero| hero.resource.is_some()),
        snapshot
            .as_ref()
            .and_then(|hero| hero.active_ability.as_ref())
            .is_some_and(|active| active.show_progress),
        app.pending_ability.is_some(),
    )
}

fn tactical_hud_height_for_rows(
    has_secondary_resource: bool,
    has_cast_progress: bool,
    has_targeting_status: bool,
) -> f32 {
    const BASE_HEIGHT: f32 = 150.0;
    const SECONDARY_RESOURCE_HEIGHT: f32 = 17.0;
    // Cast progress and targeting live above the console, over the scene.
    const CAST_PROGRESS_HEIGHT: f32 = 0.0;
    const TARGETING_STATUS_HEIGHT: f32 = 0.0;

    BASE_HEIGHT
        + if has_secondary_resource {
            SECONDARY_RESOURCE_HEIGHT
        } else {
            0.0
        }
        + if has_cast_progress {
            CAST_PROGRESS_HEIGHT
        } else {
            0.0
        }
        + if has_targeting_status {
            TARGETING_STATUS_HEIGHT
        } else {
            0.0
        }
}

#[cfg(test)]
mod tactical_hud_layout_tests {
    use eframe::egui;
    use super::{command_card_progress_rect, tactical_hud_height_for_rows};

    #[test]
    fn optional_runtime_rows_reserve_independent_vertical_space() {
        assert_eq!(tactical_hud_height_for_rows(false, false, false), 150.0);
        assert_eq!(tactical_hud_height_for_rows(true, false, false), 167.0);
        // Cast progress and targeting are viewport overlays now.
        assert_eq!(tactical_hud_height_for_rows(false, true, false), 150.0);
        assert_eq!(tactical_hud_height_for_rows(false, false, true), 150.0);
        assert_eq!(tactical_hud_height_for_rows(true, true, true), 167.0);
    }

    #[test]
    fn command_progress_does_not_cover_icon_or_cost_at_any_supported_size() {
        for side in [34.0, 42.0, 58.0] {
            let icon = egui::Rect::from_min_size(egui::pos2(13.0, 27.0), egui::Vec2::splat(side));
            let track = command_card_progress_rect(icon);
            let allocation = egui::Rect::from_min_size(icon.min, egui::vec2(side, side + 6.0));
            assert!(!icon.intersects(track));
            assert!(allocation.contains_rect(track));
            assert!(track.width() > 0.0);
        }
    }
}

fn command_card_progress_rect(icon: Rect) -> Rect {
    // The resource cost occupies the bottom of the icon. Progress has its own
    // reserved strip below the card, including at the smallest supported size.
    let inset = icon.width() * 10.0 / 58.0;
    Rect::from_min_max(
        Pos2::new(icon.left() + inset, icon.bottom() + 2.0),
        Pos2::new(icon.right() - inset, icon.bottom() + 5.0),
    )
}

/// Hexagon inside the retail portrait frame, as fractions of the frame rect.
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

fn resource_tint(name: &str) -> (Color32, Color32) {
    let name = name.to_lowercase();
    if name.contains("energ") || name.contains("энерг") {
        (Color32::from_rgb(255, 214, 90), Color32::from_rgb(222, 180, 50))
    } else if name.contains("fury") || name.contains("ярост") || name.contains("rage") {
        (Color32::from_rgb(255, 120, 100), Color32::from_rgb(205, 64, 52))
    } else if name.contains("brew") || name.contains("хмел") {
        (Color32::from_rgb(255, 170, 80), Color32::from_rgb(220, 130, 40))
    } else {
        (Color32::WHITE, Color32::from_rgb(57, 132, 218))
    }
}

/// Bottom console in the retail layout: hex portrait with level, vitals,
/// command card and talent button — all drawn with the game's own HUD art.
fn tactical_console(ui: &mut egui::Ui, app: &mut NativeApp) {
    let p = palette_of(app);
    let full = ui.max_rect();
    ui.painter().rect(
        full,
        8.0,
        p.layer,
        Stroke::new(1.0, p.stroke),
        egui::StrokeKind::Inside,
    );
    let Some((blue, slot)) = app.selected_unit else {
        ui.scope_builder(egui::UiBuilder::new().max_rect(full), |ui| {
            ui.with_layout(Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(full.height() / 2.0 - 34.0);
                    ui.label(RichText::new(icons::USER_FOCUS).size(24.0).color(p.text_tertiary));
                    ui.label(kit::semibold("Выберите героя", 15.0).color(p.text));
                    ui.label(
                        RichText::new(
                            "Щёлкните героя на карте или в панели команды — здесь появятся его способности и таланты.",
                        )
                        .size(12.5)
                        .color(p.text_secondary),
                    );
                });
            });
        });
        return;
    };
    let hero_index = roster_hero(app, blue, slot);
    let (name, role) = hero_name_role(hero_index);
    let accent = team_color(&p, blue);
    let snapshot = app.scene.as_ref().and_then(|scene| {
        app.selected_gameplay_unit_id()
            .and_then(|id| scene.hero_snapshot(id))
    });
    let level = app
        .selected_gameplay_unit_id()
        .map(|unit_id| app.hero_levels[(unit_id.saturating_sub(1) as usize).min(9)])
        .unwrap_or(1);

    let hints_width = if full.width() > 1120.0 { 250.0 } else { 0.0 };
    let width_id = egui::Id::new(HUD_WIDTH_ID);
    let previous_width = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(width_id))
        .unwrap_or(640.0);
    let left_pad = ((full.width() - hints_width - previous_width) / 2.0).max(14.0);
    // Command-card budget from the full console width (not the remaining row,
    // which shrinks while the console re-centres).
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::new("tf-hud-card-budget"),
            full.width() - hints_width - 118.0 - 10.0 - 80.0 - 40.0,
        )
    });
    let art_slot = ui.painter().add(egui::Shape::Noop);
    let mut column_rect = Rect::NOTHING;
    let content = ui
        .scope_builder(egui::UiBuilder::new().max_rect(full.shrink2(Vec2::new(0.0, 8.0))), |ui| {
            ui.horizontal(|ui| {
                ui.add_space(left_pad);
                let start = ui.cursor().left();
                // Portrait: retail hex frame around the hero art; click = camera.
                let (portrait, portrait_response) =
                    ui.allocate_exact_size(Vec2::new(118.0, 105.0), Sense::click());
                let painter = ui.painter();
                painter.add(egui::Shape::convex_polygon(
                    hex_points(portrait),
                    Color32::from_rgb(10, 12, 16),
                    Stroke::NONE,
                ));
                if let Some(texture) = app.hero_portraits.get(hero_index).and_then(Option::as_ref) {
                    paint_hex_image(painter, texture.id(), portrait, Color32::WHITE);
                }
                let frame_key = if portrait_response.hovered() {
                    "portrait-frame-hover"
                } else {
                    "portrait-frame"
                };
                if let Some(frame) = hud_texture_id(ui.ctx(), app, frame_key) {
                    ui.painter().image(
                        frame,
                        portrait,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter().add(egui::Shape::closed_line(
                        hex_points(portrait),
                        Stroke::new(3.0, accent),
                    ));
                }
                let plate = Rect::from_center_size(
                    Pos2::new(portrait.center().x, portrait.bottom() - 6.0),
                    Vec2::new(34.0, 19.0),
                );
                ui.painter().rect(
                    plate,
                    4.0,
                    Color32::from_rgba_premultiplied(8, 10, 14, 235),
                    Stroke::new(1.0, p.gold),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    plate.center(),
                    Align2::CENTER_CENTER,
                    level.to_string(),
                    egui::FontId::new(12.5, theme::semibold()),
                    Color32::from_rgb(250, 232, 180),
                );
                if kit::tip(
                    portrait_response,
                    name,
                    Some("Пробел"),
                    Some("Щелчок — камера к герою."),
                )
                .clicked()
                {
                    if let Some(unit_id) = app.selected_gameplay_unit_id() {
                        focus_camera_on_unit(app, unit_id);
                    }
                }
                ui.add_space(10.0);
                let column = ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(kit::semibold(name, 16.0).color(p.text));
                        let status = snapshot
                            .as_ref()
                            .map(|hero| {
                                format!(
                                    "{role} · {} · обзор {:.0}",
                                    if hero.moving { "движется" } else { "ожидает" },
                                    hero.sight
                                )
                            })
                            .unwrap_or_else(|| role.to_owned());
                        ui.label(RichText::new(status).size(12.0).color(p.text_secondary));
                        let failures = app
                            .scene
                            .as_ref()
                            .zip(app.selected_gameplay_unit_id())
                            .map(|(scene, unit_id)| scene.combat_numeric_failures(unit_id))
                            .unwrap_or_default();
                        if !failures.is_empty() {
                            ui.label(RichText::new(icons::WARNING).color(p.warning))
                                .on_hover_ui(|ui| {
                                    ui.set_max_width(420.0);
                                    ui.label(kit::semibold("Часть расчётов не поддерживается", 13.5));
                                    ui.label("Эффект пропущен; результат боя может отличаться от игры.");
                                    for failure in failures {
                                        ui.label(RichText::new(failure).small().monospace());
                                    }
                                });
                        }
                    });
                    let bar_width = 330.0;
                    if let Some([current, maximum]) = snapshot.as_ref().and_then(|hero| hero.life) {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_width, 17.0), Sense::hover());
                        paint_vital_bar(
                            ui,
                            app,
                            rect,
                            if maximum > 0.0 { current / maximum } else { 0.0 },
                            "bar-health",
                            Color32::WHITE,
                            Color32::from_rgb(59, 172, 87),
                            Some(format!("{current:.0} / {maximum:.0}")),
                        );
                    }
                    if let Some(hero) = snapshot.as_ref() {
                        if let (Some(resource), Some([current, maximum])) =
                            (hero.resource_name.as_deref(), hero.resource)
                        {
                            let (tint, fallback) = resource_tint(resource);
                            let (rect, response) =
                                ui.allocate_exact_size(Vec2::new(bar_width, 12.0), Sense::hover());
                            paint_vital_bar(
                                ui,
                                app,
                                rect,
                                if maximum > 0.0 { current / maximum } else { 0.0 },
                                if tint == Color32::WHITE { "bar-mana" } else { "bar-resource" },
                                tint,
                                fallback,
                                Some(format!("{current:.0} / {maximum:.0}")),
                            );
                            response.on_hover_text(format!("{resource}: {current:.0} / {maximum:.0}"));
                        }
                    }
                    ui.add_space(2.0);
                    tactical_ability_bar(ui, app);
                });
                column_rect = column.response.rect;
                ui.cursor().left() - start
            })
            .inner
        })
        .inner;
    ui.ctx().data_mut(|data| data.insert_temp(width_id, content));
    // Retail art bar behind the command card.
    if column_rect.is_positive() {
        if let Some(texture) = hud_texture_id(ui.ctx(), app, "artbar-fill") {
            let art = Rect::from_min_max(
                Pos2::new(column_rect.left() - 70.0, column_rect.bottom() - 70.0),
                Pos2::new(column_rect.right() + 26.0, column_rect.bottom() + 6.0),
            );
            let cap = (art.height() * 1.25).min(art.width() / 3.0);
            let uv_cap = 100.0 / 800.0;
            let slices = [
                (
                    Rect::from_min_max(art.min, Pos2::new(art.left() + cap, art.bottom())),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(uv_cap, 1.0)),
                ),
                (
                    Rect::from_min_max(
                        Pos2::new(art.left() + cap, art.top()),
                        Pos2::new(art.right() - cap, art.bottom()),
                    ),
                    Rect::from_min_max(Pos2::new(uv_cap, 0.0), Pos2::new(1.0 - uv_cap, 1.0)),
                ),
                (
                    Rect::from_min_max(Pos2::new(art.right() - cap, art.top()), art.max),
                    Rect::from_min_max(Pos2::new(1.0 - uv_cap, 0.0), Pos2::new(1.0, 1.0)),
                ),
            ];
            let tint = if p.dark {
                Color32::from_white_alpha(235)
            } else {
                Color32::from_white_alpha(170)
            };
            ui.painter().set(
                art_slot,
                egui::Shape::Vec(
                    slices
                        .into_iter()
                        .map(|(rect, uv)| egui::Shape::image(texture, rect, uv, tint))
                        .collect(),
                ),
            );
        }
    }
    if hints_width > 0.0 {
        let hints = Rect::from_min_max(
            Pos2::new(full.right() - hints_width, full.top() + 14.0),
            Pos2::new(full.right() - 14.0, full.bottom() - 10.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(hints), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            kit::key_hint(ui, "ПКМ", "идти");
            kit::key_hint(ui, "Shift+ПКМ", "в очередь");
            kit::key_hint(ui, "S", "стоп");
            kit::key_hint(ui, "Пробел", "камера к герою");
            kit::key_hint(ui, "Shift+СКМ", "поворот камеры");
        });
    }
}

fn tactical_ability_bar(ui: &mut egui::Ui, app: &mut NativeApp) {
    let Some(unit_id) = app.selected_gameplay_unit_id() else {
        ui.label(RichText::new("Выберите героя, чтобы открыть способности и таланты").weak());
        return;
    };
    let Some(definition) = app
        .scene
        .as_ref()
        .and_then(|scene| scene.hero_gameplay_definition(unit_id))
        .cloned()
    else {
        ui.label(RichText::new("Игровой каталог героя загружается…").weak());
        return;
    };
    let hero_index = app
        .selected_unit
        .map(|(blue, slot)| {
            if blue {
                app.blue_roster[slot]
            } else {
                app.red_roster[slot]
            }
        })
        .unwrap_or(0);
    let mut abilities = definition
        .abilities
        .iter()
        .filter(|ability| {
            app.scene.as_ref().is_some_and(|scene| {
                scene.hero_ability_command_is_visible(
                    unit_id,
                    &ability.ability_id,
                    &ability.command,
                )
            })
        })
        .cloned()
        .collect::<Vec<_>>();
    let active_button_state = app
        .scene
        .as_ref()
        .and_then(|scene| scene.hero_snapshot(unit_id))
        .and_then(|snapshot| snapshot.active_ability);
    let has_visible_heroic = abilities
        .iter()
        .any(|ability| ability.slot.eq_ignore_ascii_case("Heroic"));
    let mut visible_slots = std::collections::HashSet::<String>::new();
    abilities.retain(|ability| visible_slots.insert(ability.slot.to_ascii_lowercase()));
    abilities.sort_by_key(|ability| ability_slot_order(&ability.slot));
    let command_card_count = abilities.len() + usize::from(!has_visible_heroic);
    // Budget published by the console: full width minus portrait, talent
    // button and the key-hint column.
    let budget = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(egui::Id::new("tf-hud-card-budget")))
        .unwrap_or_else(|| ui.available_width() - 80.0);
    let inter_card_width = command_card_count.saturating_sub(1) as f32 * 7.0;
    let button_side = if command_card_count == 0 {
        56.0
    } else {
        ((budget - inter_card_width) / command_card_count as f32).clamp(36.0, 56.0)
    };
    let level = app.hero_levels[(unit_id.saturating_sub(1) as usize).min(9)];
    let unspent_talent_tiers = [1_u8, 4, 7, 10, 13, 16, 20]
        .iter()
        .enumerate()
        .filter(|(tier_index, required)| {
            let tier = *tier_index as u8 + 1;
            level >= **required
                && definition.talents.iter().any(|talent| talent.tier == tier)
                && !app
                    .selected_talents
                    .get(&unit_id)
                    .is_some_and(|tiers| tiers.contains_key(&tier))
        })
        .count();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;

        // Keep the retail command-card group on one baseline. The M3-derived
        // icon/frame art scales as one unit when the viewport is narrow;
        // wrapping would place a second row outside the fixed HUD panel.
        let icon_inset = (button_side * 5.0 / 58.0).clamp(3.0, 5.0);
        let hotkey_font = (button_side * 11.0 / 58.0).clamp(8.0, 11.0);
        let cost_font = (button_side * 9.0 / 58.0).clamp(7.0, 9.0);

        for ability in abilities {
            let ui_definition = crate::game_ui_catalog::button(&ability.button_id);
            let static_definition =
                crate::hero_catalog::ability_by_button(hero_index, &ability.button_id);
            let icon_path = ability.icon_path.as_deref();
            let live_costs = app.scene.as_ref()
                .and_then(|scene| scene.hero_ability_live_costs(unit_id, &ability.ability_id));
            let cooldown_remaining = app
                .scene
                .as_ref()
                .and_then(|scene| {
                    scene.hero_ability_cooldown_remaining(unit_id, &ability.ability_id)
                })
                .unwrap_or(0.0);
            let charge_state = app
                .scene
                .as_ref()
                .and_then(|scene| scene.hero_ability_charge_state(unit_id, &ability.ability_id));
            let ability_enabled = app
                .scene
                .as_ref()
                .is_some_and(|scene| scene.hero_ability_is_enabled(unit_id, &ability.ability_id));
            let icon = icon_path.and_then(|path| ability_icon_id(ui.ctx(), app, path));
            let hotkey = ability_hotkey(&ability.slot);
            let selected = app.pending_ability.as_ref().is_some_and(|pending| {
                pending.unit_id == unit_id
                    && pending
                        .definition
                        .ability_id
                        .eq_ignore_ascii_case(&ability.ability_id)
            });
            let (allocation, mut response) =
                ui.allocate_exact_size(Vec2::new(button_side, button_side + 6.0), Sense::click());
            let rect = Rect::from_min_size(allocation.min, Vec2::splat(button_side));
            let visual_rect = if response.is_pointer_button_down_on() && ability_enabled {
                rect.translate(Vec2::new(0.0, 1.5)).shrink(0.75)
            } else {
                rect
            };
            let painter = ui.painter_at(allocation);
            paint_command_card_mask(&painter, visual_rect.shrink(icon_inset), Color32::BLACK);
            if let Some(texture) = icon {
                paint_command_card_image(
                    &painter,
                    texture,
                    visual_rect.shrink(icon_inset),
                    Color32::WHITE,
                );
            } else {
                painter.text(
                    visual_rect.center(),
                    Align2::CENTER_CENTER,
                    icons::SPARKLE,
                    egui::FontId::proportional(22.0),
                    Color32::from_rgb(190, 200, 210),
                );
            }
            let frame_key = if !ability_enabled {
                "ability-disabled"
            } else if selected || response.hovered() {
                "ability-hover"
            } else {
                "ability-normal"
            };
            let frame = hud_texture_id(ui.ctx(), app, frame_key);
            paint_command_card_frame(&painter, frame, visual_rect);
            // Hotkey plate, readable over any icon art.
            let plate = Rect::from_center_size(
                visual_rect.left_top() + Vec2::new(hotkey_font * 0.9, hotkey_font * 0.85),
                Vec2::new(hotkey_font * 1.55, hotkey_font * 1.45),
            );
            painter.rect(
                plate,
                3.0,
                Color32::from_rgba_premultiplied(6, 8, 12, 225),
                Stroke::new(1.0, Color32::from_rgba_premultiplied(120, 130, 150, 200)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                plate.center(),
                Align2::CENTER_CENTER,
                hotkey,
                egui::FontId::new(hotkey_font + 0.5, theme::semibold()),
                Color32::WHITE,
            );
            if let Some((_, cost)) = live_costs.as_ref().and_then(|(_, costs)| costs.first()) {
                painter.text(
                    visual_rect.right_bottom() - Vec2::new(7.0, 6.0),
                    Align2::RIGHT_BOTTOM,
                    format!("{cost:.0}"),
                    egui::FontId::monospace(cost_font),
                    Color32::from_rgb(112, 190, 255),
                );
            }
            if let Some((current, maximum, hide_count)) = charge_state {
                if !hide_count {
                    let badge_center = visual_rect.right_top() + Vec2::new(-9.0, 9.0);
                    painter.circle_filled(badge_center, 8.0, Color32::from_black_alpha(210));
                    painter.circle_stroke(
                        badge_center,
                        8.0,
                        egui::Stroke::new(1.0, Color32::from_rgb(235, 199, 92)),
                    );
                    painter.text(
                        badge_center,
                        Align2::CENTER_CENTER,
                        if maximum > 9 {
                            format!("{current}")
                        } else {
                            current.to_string()
                        },
                        egui::FontId::monospace(10.0),
                        Color32::WHITE,
                    );
                }
            }
            let cooldown_blocks_cast = charge_state.is_none_or(|(current, _, _)| current == 0);
            if cooldown_remaining > 0.0 && cooldown_blocks_cast {
                paint_command_card_mask(
                    &painter,
                    visual_rect.shrink(icon_inset),
                    Color32::from_black_alpha(155),
                );
                painter.text(
                    visual_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{cooldown_remaining:.1}"),
                    egui::FontId::proportional((button_side * 0.3).clamp(10.0, 16.0)),
                    Color32::WHITE,
                );
            }
            if let Some(active) = active_button_state.as_ref().filter(|active| {
                active.ability_id.eq_ignore_ascii_case(&ability.ability_id) && active.show_progress
            }) {
                let track = command_card_progress_rect(rect);
                if let Some(background) = hud_texture_id(ui.ctx(), app, "cast-background") {
                    painter.image(
                        background,
                        track,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let progress = active.progress.clamp(0.0, 1.0);
                let fill = Rect::from_min_max(
                    track.min,
                    Pos2::new(track.min.x + track.width() * progress, track.max.y),
                );
                if fill.width() > 0.0 {
                    if let Some(texture) = hud_texture_id(ui.ctx(), app, "cast-fill") {
                        painter.image(
                            texture,
                            fill,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(progress, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }
            }
            let name = ui_definition
                .map(|definition| definition.name.as_str())
                .or_else(|| static_definition.map(|definition| definition.name.as_str()))
                .unwrap_or(ability.button_id.as_ref());
            let description = ui_definition
                .map(|definition| definition.description.as_str())
                .or_else(|| static_definition.map(|definition| definition.description.as_str()))
                .unwrap_or_default();
            response = response.on_hover_ui(|ui| {
                ui.set_max_width(340.0);
                ui.label(RichText::new(format!("[{hotkey}] {name}")).strong());
                if let Some(error) = icon_path.and_then(|path| app.runtime_ui_assets.failure(path)) {
                    ui.colored_label(Color32::LIGHT_RED,
                        format!("Иконка из игры недоступна: {error}"));
                }
                if !description.is_empty() {
                    ui.label(description);
                }
                let mut details = Vec::new();
                if let Some(range) = ability.range {
                    details.push(format!("дальность {range:.1}"));
                }
                if let Some((cooldown, _)) = &live_costs {
                    details.push(format!("перезарядка {cooldown:.1} сек."));
                }
                if let Some((_, costs)) = &live_costs {
                    for (vital, amount) in costs {
                        details.push(format!("{vital}: {amount:.0}"));
                    }
                }
                if !details.is_empty() {
                    ui.label(RichText::new(details.join(" · ")).small().weak());
                }
                ui.label(
                    RichText::new(format!(
                        "{} · {}",
                        ability.catalog_class, ability.ability_id
                    ))
                    .monospace()
                    .small()
                    .weak(),
                );
            });
            let instant = app
                .scene
                .as_ref()
                .is_some_and(|scene| scene.hero_ability_is_instant(unit_id, &ability.ability_id));
            let pointer_pressed = response.hovered()
                && ability_enabled
                && ui.input(|input| input.pointer.button_pressed(egui::PointerButton::Primary));
            let pointer_release_command =
                instant && has_conditional_pointer_release(app, unit_id, &ability);
            let armed_here = app.armed_pointer_ability.as_ref().is_some_and(|armed| {
                armed.unit_id == unit_id
                    && armed.slot.eq_ignore_ascii_case(&ability.slot)
                    && armed.button_id.eq_ignore_ascii_case(&ability.button_id)
            });
            if pointer_pressed && pointer_release_command {
                cancel_pending_ability(app);
                let queued = ui.input(|input| input.modifiers.shift);
                if app.scene.as_ref().is_some_and(|scene| {
                    scene.command_hero_ability(unit_id, &ability.ability_id, [0.0; 2], queued)
                }) {
                    app.armed_pointer_ability = Some(crate::ArmedPointerAbility {
                        unit_id,
                        slot: ability.slot.to_string(),
                        button_id: ability.button_id.to_string(),
                        initial_ability_id: ability.ability_id.to_string(),
                    });
                }
            } else if response.clicked() && ability_enabled && !armed_here {
                if instant {
                    cancel_pending_ability(app);
                    let queued = ui.input(|input| input.modifiers.shift);
                    if app.scene.as_ref().is_some_and(|scene| {
                        scene.command_hero_ability(unit_id, &ability.ability_id, [0.0; 2], queued)
                    }) {
                        app.pending_ability = None;
                    }
                } else {
                    begin_pending_ability(
                        app,
                        crate::PendingAbility {
                            unit_id,
                            definition: ability,
                            release_key: None,
                            release_pointer: false,
                        },
                    );
                }
            }
        }

        if !has_visible_heroic {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(button_side), Sense::click());
            let painter = ui.painter_at(rect);
            if let Some(locked) = hud_texture_id(ui.ctx(), app, "ability-locked") {
                painter.image(
                    locked,
                    rect.shrink(button_side * 0.1),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                paint_command_card_mask(&painter, rect.shrink(icon_inset), Color32::BLACK);
                let frame = hud_texture_id(ui.ctx(), app, "ability-disabled");
                paint_command_card_frame(&painter, frame, rect);
            }
            painter.text(
                rect.left_top() + Vec2::new(hotkey_font * 0.9, hotkey_font * 0.85),
                Align2::CENTER_CENTER,
                "R",
                egui::FontId::new(hotkey_font + 0.5, theme::semibold()),
                Color32::from_rgb(150, 158, 170),
            );
            if kit::tip(
                response,
                "Героическая способность",
                Some("R"),
                Some("Выбирается талантом 10-го уровня. Щелчок открывает таланты."),
            )
            .clicked()
            {
                app.talent_panel_open = true;
            }
        }

        // Retail talent button with a pulse while a tier is waiting.
        ui.add_space(6.0);
        let talent_size = Vec2::new(button_side * 0.82, button_side * 0.98);
        let (rect, response) = ui.allocate_exact_size(talent_size, Sense::click());
        let painter = ui.painter_at(rect.expand(8.0));
        if unspent_talent_tiers > 0 {
            let time = ui.input(|input| input.time) as f32;
            let pulse = 0.5 + 0.5 * (time * 3.2).sin();
            painter.rect_filled(
                rect.expand(3.0 + 2.0 * pulse),
                8.0,
                kit::with_alpha(Color32::from_rgb(90, 200, 255), 0.18 + 0.22 * pulse),
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        let key = if response.hovered() {
            "talents-hover"
        } else {
            "talents-normal"
        };
        if let Some(texture) = hud_texture_id(ui.ctx(), app, key) {
            painter.image(
                texture,
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 0.5)),
                Color32::WHITE,
            );
        } else {
            painter.rect_filled(rect, 6.0, Color32::from_rgb(28, 60, 86));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                icons::TREE_STRUCTURE,
                egui::FontId::proportional(20.0),
                Color32::WHITE,
            );
        }
        if unspent_talent_tiers > 0 {
            let badge = rect.right_top() + Vec2::new(-3.0, 3.0);
            painter.circle_filled(badge, 8.0, Color32::from_rgb(232, 192, 100));
            painter.text(
                badge,
                Align2::CENTER_CENTER,
                unspent_talent_tiers.to_string(),
                egui::FontId::new(11.0, theme::semibold()),
                Color32::from_rgb(40, 28, 6),
            );
        }
        let body = if unspent_talent_tiers > 0 {
            format!("Доступно ярусов для выбора: {unspent_talent_tiers}. Уровень {level}.")
        } else {
            format!("Уровень {level}. Все доступные таланты выбраны.")
        };
        if kit::tip(response, "Таланты", Some("Ctrl+T"), Some(&body)).clicked() {
            app.talent_panel_open = !app.talent_panel_open;
        }
    });
}

fn ability_slot_order(slot: &str) -> u8 {
    match slot.to_ascii_lowercase().as_str() {
        "ability1" => 0,
        "ability2" => 1,
        "ability3" => 2,
        "heroic" => 3,
        "trait" => 4,
        "active1" => 5,
        "active2" => 6,
        "active3" => 7,
        "active4" => 8,
        "active5" => 9,
        "active6" => 10,
        _ => 11,
    }
}

pub(crate) fn ability_hotkey(slot: &str) -> &'static str {
    match slot.to_ascii_lowercase().as_str() {
        "ability1" => "Q",
        "ability2" => "W",
        "ability3" => "E",
        "heroic" => "R",
        "trait" => "D",
        "active1" => "1",
        "active2" => "2",
        "active3" => "3",
        "active4" => "4",
        "active5" => "5",
        "active6" => "6",
        _ => "·",
    }
}

fn visible_ability_for_slot(
    app: &NativeApp,
    unit_id: u32,
    slot: &str,
) -> Option<hots_import::gameplay_catalog::HeroAbilityGameplayDefinition> {
    let scene = app.scene.as_ref()?;
    let hero = scene.hero_gameplay_definition(unit_id)?;
    hero.abilities
        .iter()
        .find(|ability| {
            ability.slot.eq_ignore_ascii_case(slot)
                && scene.hero_ability_command_is_visible(
                    unit_id,
                    &ability.ability_id,
                    &ability.command,
                )
                && scene.hero_ability_is_available(unit_id, &ability.ability_id)
        })
        .cloned()
}

fn has_conditional_pointer_release(
    app: &NativeApp,
    unit_id: u32,
    initial: &hots_import::gameplay_catalog::HeroAbilityGameplayDefinition,
) -> bool {
    let Some(scene) = app.scene.as_ref() else {
        return false;
    };
    scene.hero_gameplay_definition(unit_id).is_some_and(|hero| {
        hero.abilities.iter().any(|alternative| {
            !alternative
                .ability_id
                .eq_ignore_ascii_case(&initial.ability_id)
                && alternative.slot.eq_ignore_ascii_case(&initial.slot)
                && alternative
                    .button_id
                    .eq_ignore_ascii_case(&initial.button_id)
                && alternative.command_show_validator_id.is_some()
                && scene.hero_ability_is_loadout_available(unit_id, &alternative.ability_id)
        })
    })
}

fn cancel_pending_ability(app: &mut NativeApp) -> bool {
    let Some(pending) = app.pending_ability.take() else {
        return false;
    };
    if pending.release_pointer {
        app.armed_pointer_ability = None;
    }
    if let Some(scene) = app.scene.as_ref() {
        scene.cancel_hero_ability_targeting(pending.unit_id, &pending.definition.ability_id);
    }
    true
}

fn begin_pending_ability(app: &mut NativeApp, pending: crate::PendingAbility) {
    if app.pending_ability.as_ref().is_some_and(|current| {
        current.unit_id == pending.unit_id
            && current
                .definition
                .ability_id
                .eq_ignore_ascii_case(&pending.definition.ability_id)
    }) {
        return;
    }
    cancel_pending_ability(app);
    if app.scene.as_ref().is_some_and(|scene| {
        scene.begin_hero_ability_targeting(pending.unit_id, &pending.definition.ability_id)
    }) {
        app.pending_ability = Some(pending);
    }
}

fn handle_ability_hotkeys(ui: &egui::Ui, app: &mut NativeApp) {
    if ui.ctx().wants_keyboard_input() {
        return;
    }
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        cancel_pending_ability(app);
        return;
    }
    let pressed = ui.input(|input| {
        [
            (egui::Key::Q, "Ability1"),
            (egui::Key::W, "Ability2"),
            (egui::Key::E, "Ability3"),
            (egui::Key::R, "Heroic"),
            (egui::Key::D, "Trait"),
            (egui::Key::Num1, "Active1"),
            (egui::Key::Num2, "Active2"),
            (egui::Key::Num3, "Active3"),
            (egui::Key::Num4, "Active4"),
            (egui::Key::Num5, "Active5"),
            (egui::Key::Num6, "Active6"),
        ]
        .into_iter()
        .find_map(|(key, slot)| input.key_pressed(key).then_some((key, slot)))
    });
    let Some(unit_id) = app.selected_gameplay_unit_id() else {
        return;
    };
    if ui.input(|input| input.key_pressed(egui::Key::S)) {
        cancel_pending_ability(app);
        app.armed_pointer_ability = None;
        if let Some(scene) = app.scene.as_ref() {
            scene.command_hero_stop(unit_id);
        }
        return;
    }
    if let Some((_, slot)) = pressed {
        app.armed_pointer_ability = None;
        let Some(definition) = visible_ability_for_slot(app, unit_id, slot) else {
            return;
        };
        let instant = app
            .scene
            .as_ref()
            .is_some_and(|scene| scene.hero_ability_is_instant(unit_id, &definition.ability_id));
        if instant {
            cancel_pending_ability(app);
            let queued = ui.input(|input| input.modifiers.shift);
            if app.scene.as_ref().is_some_and(|scene| {
                scene.command_hero_ability(unit_id, &definition.ability_id, [0.0; 2], queued)
            }) {
                app.pending_ability = None;
            }
        } else {
            begin_pending_ability(
                app,
                crate::PendingAbility {
                    unit_id,
                    definition,
                    release_key: None,
                    release_pointer: false,
                },
            );
        }
        return;
    }

    // Channel abilities expose their release alternative through the exact
    // command ShowValidator once the effect-owned channel behavior is active.
    // While the authored key remains held, enter its target mode; key-up then
    // confirms at the live cursor point in the viewport.
    let held_or_released = ui.input(|input| {
        [
            (egui::Key::Q, "Ability1"),
            (egui::Key::W, "Ability2"),
            (egui::Key::E, "Ability3"),
            (egui::Key::R, "Heroic"),
            (egui::Key::D, "Trait"),
        ]
        .into_iter()
        .find(|(key, _)| input.key_down(*key) || input.key_released(*key))
    });
    let Some((key, slot)) = held_or_released else {
        return;
    };
    let Some(definition) = visible_ability_for_slot(app, unit_id, slot) else {
        return;
    };
    if definition.command_show_validator_id.is_none() {
        return;
    }
    let released = ui.input(|input| input.key_released(key));
    if definition.targeting_mode == hots_import::gameplay_catalog::HeroAbilityTargetingMode::Target
    {
        if app.pending_ability.as_ref().is_none_or(|pending| {
            !pending
                .definition
                .ability_id
                .eq_ignore_ascii_case(&definition.ability_id)
        }) {
            begin_pending_ability(
                app,
                crate::PendingAbility {
                    unit_id,
                    definition,
                    release_key: Some(key),
                    release_pointer: false,
                },
            );
        }
    } else if released {
        cancel_pending_ability(app);
        let queued = ui.input(|input| input.modifiers.shift);
        let _ = app.scene.as_ref().is_some_and(|scene| {
            scene.command_hero_ability(unit_id, &definition.ability_id, [0.0; 2], queued)
        });
    }
}

fn handle_armed_pointer_ability(ui: &egui::Ui, app: &mut NativeApp) {
    let Some(armed) = app.armed_pointer_ability.clone() else {
        return;
    };
    let (held, released) = ui.input(|input| {
        (
            input.pointer.primary_down(),
            input.pointer.button_released(egui::PointerButton::Primary),
        )
    });
    if !held && !released {
        app.armed_pointer_ability = None;
        return;
    }
    if app.selected_gameplay_unit_id() != Some(armed.unit_id) {
        app.armed_pointer_ability = None;
        cancel_pending_ability(app);
        return;
    }
    let Some(definition) = visible_ability_for_slot(app, armed.unit_id, &armed.slot) else {
        if released {
            app.armed_pointer_ability = None;
            cancel_pending_ability(app);
        }
        return;
    };
    let is_release_alternative = !definition
        .ability_id
        .eq_ignore_ascii_case(&armed.initial_ability_id)
        && definition.button_id.eq_ignore_ascii_case(&armed.button_id)
        && definition.command_show_validator_id.is_some();
    if !is_release_alternative {
        if released {
            app.armed_pointer_ability = None;
            cancel_pending_ability(app);
        }
        return;
    }
    if definition.targeting_mode == hots_import::gameplay_catalog::HeroAbilityTargetingMode::Target
    {
        if app.pending_ability.as_ref().is_none_or(|pending| {
            !pending
                .definition
                .ability_id
                .eq_ignore_ascii_case(&definition.ability_id)
        }) {
            begin_pending_ability(
                app,
                crate::PendingAbility {
                    unit_id: armed.unit_id,
                    definition,
                    release_key: None,
                    release_pointer: true,
                },
            );
        }
    } else if released {
        app.armed_pointer_ability = None;
        cancel_pending_ability(app);
        let queued = ui.input(|input| input.modifiers.shift);
        let _ = app.scene.as_ref().is_some_and(|scene| {
            scene.command_hero_ability(armed.unit_id, &definition.ability_id, [0.0; 2], queued)
        });
    }
}

fn tactical_talent_window(context: &egui::Context, app: &mut NativeApp) {
    let Some(unit_id) = app.selected_gameplay_unit_id() else {
        app.talent_panel_open = false;
        return;
    };
    let Some(definition) = app
        .scene
        .as_ref()
        .and_then(|scene| scene.hero_gameplay_definition(unit_id))
        .cloned()
    else {
        return;
    };
    let p = palette_of(app);
    let hero_name = app
        .selected_unit
        .map(|(blue, slot)| hero_name_role(roster_hero(app, blue, slot)).0)
        .unwrap_or("Герой");
    let mut open = app.talent_panel_open;
    kit::window(egui_phosphor::regular::TREE_STRUCTURE, format!("Таланты · {hero_name}"), "tactical_talents")
        .open(&mut open)
        .resizable(true)
        .default_width(640.0)
        .show(context, |ui| {
            let level_index = (unit_id.saturating_sub(1) as usize).min(9);
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::TREE_STRUCTURE).size(16.0).color(p.text_secondary));
                ui.label(RichText::new("Тестовый уровень героя").color(p.text));
                ui.add(egui::Slider::new(&mut app.hero_levels[level_index], 1..=20));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    kit::shortcut_keys(ui, "Ctrl+T");
                });
            });
            ui.add_space(6.0);
            for tier in 1_u8..=7 {
                let required_level = [1, 4, 7, 10, 13, 16, 20][tier as usize - 1];
                let unlocked = app.hero_levels[level_index] >= required_level;
                Frame::new()
                    .fill(if unlocked { p.layer } else { kit::mix(p.layer, p.base, 0.5) })
                    .stroke(Stroke::new(1.0, p.stroke))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (badge, _) = ui.allocate_exact_size(Vec2::new(40.0, 46.0), Sense::hover());
                    ui.painter().text(
                        badge.center() - Vec2::new(0.0, 6.0),
                        Align2::CENTER_CENTER,
                        format!("{required_level}"),
                        egui::FontId::new(18.0, theme::semibold()),
                        if unlocked { p.gold } else { p.text_tertiary },
                    );
                    ui.painter().text(
                        badge.center() + Vec2::new(0.0, 12.0),
                        Align2::CENTER_CENTER,
                        if unlocked { "уровень" } else { icons::LOCK_SIMPLE },
                        egui::FontId::proportional(10.5),
                        p.text_tertiary,
                    );
                    let mut chosen_name = None::<String>;
                    for talent in definition
                        .talents
                        .iter()
                        .filter(|talent| talent.tier == tier)
                    {
                        let prerequisite_met =
                            talent
                                .prerequisite_talent_id
                                .as_deref()
                                .is_none_or(|prerequisite| {
                                    app.selected_talents.get(&unit_id).is_some_and(|tiers| {
                                        tiers.values().any(|selected| {
                                            selected.eq_ignore_ascii_case(prerequisite)
                                        })
                                    })
                                });
                        let available = unlocked && prerequisite_met;
                        let ui_talent = crate::game_ui_catalog::talent(&talent.talent_id);
                        let selected = app
                            .selected_talents
                            .get(&unit_id)
                            .and_then(|tiers| tiers.get(&tier))
                            .is_some_and(|selected| {
                                selected.eq_ignore_ascii_case(&talent.talent_id)
                            });
                        let icon = talent.icon_path.as_deref()
                            .and_then(|path| ability_icon_id(ui.ctx(), app, path));
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                        let icon_rect = rect.shrink(5.0);
                        if let Some(background) = hud_texture_id(ui.ctx(), app, "talent-bg") {
                            ui.painter().image(
                                background,
                                icon_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().rect_filled(icon_rect, 3.0, Color32::from_rgb(16, 20, 25));
                        }
                        if let Some(icon) = icon {
                            ui.painter().image(
                                icon,
                                icon_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                if available || selected {
                                    Color32::WHITE
                                } else {
                                    Color32::from_gray(70)
                                },
                            );
                        }
                        let frame_key = if selected {
                            "talent-chosen"
                        } else if available {
                            "talent-available"
                        } else {
                            "talent-unavailable"
                        };
                        if let Some(frame) = hud_texture_id(ui.ctx(), app, frame_key) {
                            ui.painter().image(
                                frame,
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                if available && response.hovered() && !selected {
                                    Color32::WHITE
                                } else if available || selected {
                                    Color32::from_gray(225)
                                } else {
                                    Color32::from_gray(150)
                                },
                            );
                        } else {
                            ui.painter().rect_stroke(
                                icon_rect,
                                3.0,
                                Stroke::new(
                                    if selected { 2.0 } else { 1.0 },
                                    if selected { p.gold } else { p.stroke_strong },
                                ),
                                egui::StrokeKind::Outside,
                            );
                        }
                        let name = ui_talent
                            .map(|talent| talent.name.as_str())
                            .unwrap_or(talent.talent_id.as_ref());
                        if selected {
                            chosen_name = Some(name.to_owned());
                        }
                        let response = response.on_hover_ui(|ui| {
                            ui.set_max_width(360.0);
                            ui.label(kit::semibold(name, 14.0));
                            if let Some(error) = talent.icon_path.as_deref()
                                .and_then(|path| app.runtime_ui_assets.failure(path))
                            {
                                ui.colored_label(p.danger,
                                    format!("Иконка из игры недоступна: {error}"));
                            }
                            if let Some(talent) = ui_talent {
                                ui.label(&talent.description);
                                if let Some(source) = talent.icon_source.as_deref() {
                                    ui.label(RichText::new(source).monospace().small().weak());
                                }
                            }
                            if let Some(prerequisite) = talent.prerequisite_talent_id.as_deref() {
                                ui.label(
                                    RichText::new(format!("Требуется: {prerequisite}")).color(
                                        if prerequisite_met {
                                            p.success
                                        } else {
                                            p.danger
                                        },
                                    ),
                                );
                            }
                            if !unlocked {
                                ui.label(
                                    RichText::new(format!("Откроется на {required_level} уровне"))
                                        .color(p.text_tertiary),
                                );
                            }
                        });
                        if available && response.clicked() {
                            app.selected_talents
                                .entry(unit_id)
                                .or_default()
                                .insert(tier, talent.talent_id.to_string());
                            if let Some(selected) = app.selected_talents.get_mut(&unit_id) {
                                loop {
                                    let selected_ids =
                                        selected.values().cloned().collect::<Vec<_>>();
                                    let invalid_tier = selected.iter().find_map(|(tier, id)| {
                                        definition
                                            .talents
                                            .iter()
                                            .find(|candidate| {
                                                candidate.talent_id.eq_ignore_ascii_case(id)
                                            })
                                            .and_then(|candidate| {
                                                candidate
                                                    .prerequisite_talent_id
                                                    .as_deref()
                                                    .filter(|prerequisite| {
                                                        !selected_ids.iter().any(|selected| {
                                                            selected
                                                                .eq_ignore_ascii_case(prerequisite)
                                                        })
                                                    })
                                                    .map(|_| *tier)
                                            })
                                    });
                                    let Some(invalid_tier) = invalid_tier else {
                                        break;
                                    };
                                    selected.remove(&invalid_tier);
                                }
                            }
                            if let (Some(scene), Some(selected)) =
                                (app.scene.as_ref(), app.selected_talents.get(&unit_id))
                            {
                                scene.set_selected_talents(
                                    unit_id,
                                    selected.values().map(String::as_str),
                                );
                            }
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(chosen_name.unwrap_or_else(|| {
                            if unlocked { "Не выбран".to_owned() } else { String::new() }
                        }))
                        .size(12.5)
                        .color(p.text_secondary),
                    );
                });
                    });
                ui.add_space(2.0);
            }
            if let Some(scene) = app.scene.as_ref() {
                let unsupported = scene.unsupported_talent_modifications(unit_id);
                if !unsupported.is_empty() {
                    ui.add_space(4.0);
                    kit::info_bar(
                        ui,
                        p.warning,
                        icons::WARNING,
                        "Неподдержанные retail-модификации",
                        "Эти эффекты талантов пока не моделируются:",
                    );
                    for entry in unsupported.iter() {
                        ui.label(RichText::new(entry.as_ref()).monospace().small().weak());
                    }
                }
            }
        });
    app.talent_panel_open = open;
}

fn ability_command_status(state: &AbilityCommandState) -> (Color32, String) {
    match &state.availability {
        AbilityCommandAvailability::Ready => (
            Color32::from_rgb(91, 218, 145),
            "Можно применить".to_owned(),
        ),
        AbilityCommandAvailability::DisabledByBehavior { behavior_id } => (
            Color32::from_rgb(236, 118, 102),
            format!("Отключено эффектом: {behavior_id}"),
        ),
        AbilityCommandAvailability::Cooldown { remaining_seconds } => (
            Color32::from_rgb(236, 165, 80),
            format!("Перезарядка: {remaining_seconds:.1} с"),
        ),
        AbilityCommandAvailability::InsufficientVital {
            current, required, ..
        } => (
            Color32::from_rgb(236, 118, 102),
            format!("Недостаточно ресурса: {current:.0}/{required:.0}"),
        ),
        AbilityCommandAvailability::UnitTargetRequired => (
            Color32::from_rgb(236, 118, 102),
            "Требуется цель-юнит".to_owned(),
        ),
        AbilityCommandAvailability::InvalidTarget => (
            Color32::from_rgb(236, 118, 102),
            "Цель запрещена TargetFilters".to_owned(),
        ),
        AbilityCommandAvailability::OutOfRange { distance, maximum } => (
            Color32::from_rgb(236, 118, 102),
            format!("Вне дальности: {distance:.1}/{maximum:.1}"),
        ),
        AbilityCommandAvailability::BelowMinimumRange { distance, minimum } => (
            Color32::from_rgb(236, 118, 102),
            format!("Слишком близко: {distance:.1}/{minimum:.1}"),
        ),
        AbilityCommandAvailability::OutsideArc { angle, maximum } => (
            Color32::from_rgb(236, 118, 102),
            format!("Вне дуги: {angle:.1}°/{maximum:.1}°"),
        ),
        AbilityCommandAvailability::TargetNotVisible => (
            Color32::from_rgb(236, 118, 102),
            "Цель не видна команде".to_owned(),
        ),
        AbilityCommandAvailability::CursorValidatorRejected { validator_id } => (
            Color32::from_rgb(236, 118, 102),
            format!("Отклонено: {validator_id}"),
        ),
        AbilityCommandAvailability::Unsupported { reason } => (
            Color32::from_rgb(236, 165, 80),
            format!("Не поддержано: {reason}"),
        ),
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
            if app.engine_shown && app.engine.is_some() {
                crate::engine_ui::workspace(ui, rect, &response, app);
                return;
            }

            if response.hovered() {
                let scroll = ui.input(|input| input.smooth_scroll_delta.y);
                if scroll.abs() > f32::EPSILON {
                    app.camera_zoom = (app.camera_zoom * (-scroll * 0.0015).exp()).clamp(0.18, 4.0);
                }
            }
            let pointer_delta = ui.input(|input| input.pointer.delta());
            let shift = ui.input(|input| input.modifiers.shift);
            if shift && response.dragged_by(egui::PointerButton::Middle) {
                if matches!(app.camera, CameraMode::Top | CameraMode::Fit) {
                    app.camera = CameraMode::Free;
                    app.camera_pitch = 1.18;
                }
                app.camera_yaw -= pointer_delta.x * 0.008;
                app.camera_pitch = (app.camera_pitch + pointer_delta.y * 0.006).clamp(0.08, 1.54);
            } else if response.dragged_by(egui::PointerButton::Middle) {
                let scale = app.camera_zoom * 0.16;
                if matches!(app.camera, CameraMode::Top | CameraMode::Fit) {
                    app.camera_pan.x -= pointer_delta.x * scale;
                    app.camera_pan.y += pointer_delta.y * scale;
                } else {
                    // Move in the current camera's horizontal screen basis.
                    // camera_pan stores authored map X/Y, while renderer Z is
                    // -mapY, hence the asymmetric conversion below.
                    let (sin_yaw, cos_yaw) = app.camera_yaw.sin_cos();
                    app.camera_pan.x +=
                        (-cos_yaw * pointer_delta.x - sin_yaw * pointer_delta.y) * scale;
                    app.camera_pan.y +=
                        (-sin_yaw * pointer_delta.x + cos_yaw * pointer_delta.y) * scale;
                }
            }

            let mut ability_preview_overlay = None;
            let mut release_cast = None::<(u32, String, [f32; 2], bool)>;
            let mut release_cancel = false;
            if app.workspace == Workspace::Tactics {
                handle_ability_hotkeys(ui, app);
                handle_armed_pointer_ability(ui, app);
                if app.center_camera_while_space
                    && ui.input(|input| input.key_down(egui::Key::Space))
                {
                    let centered_pan = app
                        .scene
                        .as_ref()
                        .zip(app.selected_gameplay_unit_id())
                        .and_then(|(scene, unit_id)| {
                            scene
                                .hero_snapshot(unit_id)
                                .map(|hero| scene.camera_pan_for_map_position(hero.position))
                        });
                    if let Some(centered_pan) = centered_pan {
                        app.camera_pan = centered_pan;
                    }
                }
                let preview_target = app
                    .pending_ability
                    .as_ref()
                    .zip(app.scene.as_ref())
                    .and_then(|(pending, scene)| {
                        let pointer = ui.input(|input| input.pointer.hover_pos())?;
                        if !rect.contains(pointer) {
                            return None;
                        }
                        let target = scene.map_position_at_screen(
                            rect,
                            pointer,
                            app.camera,
                            app.camera_yaw,
                            app.camera_pitch,
                            app.camera_pan,
                            app.camera_zoom,
                        )?;
                        Some((scene, pending, target, pointer))
                    });
                if let Some((scene, pending, target, pointer)) = preview_target {
                    let state = scene.hero_ability_command_state(
                        pending.unit_id,
                        &pending.definition.ability_id,
                        target,
                    );
                    scene.preview_hero_ability(
                        pending.unit_id,
                        &pending.definition.ability_id,
                        target,
                    );
                    let release_requested = pending
                        .release_key
                        .is_some_and(|key| ui.input(|input| input.key_released(key)))
                        || (pending.release_pointer
                            && ui.input(|input| {
                                input.pointer.button_released(egui::PointerButton::Primary)
                            }));
                    if release_requested {
                        if state.can_cast() {
                            release_cast = Some((
                                pending.unit_id,
                                pending.definition.ability_id.to_string(),
                                target,
                                shift,
                            ));
                        } else {
                            release_cancel = true;
                        }
                    }
                    let (color, label) = ability_command_status(&state);
                    if !release_requested {
                        ability_preview_overlay = Some((
                            pending.unit_id,
                            pending.definition.ability_id.to_string(),
                            target,
                            pointer,
                            state,
                            color,
                            label,
                        ));
                    }
                } else {
                    let terminal_release_without_map_target =
                        app.pending_ability.as_ref().is_some_and(|pending| {
                            pending
                                .release_key
                                .is_some_and(|key| ui.input(|input| input.key_released(key)))
                                || (pending.release_pointer
                                    && ui.input(|input| {
                                        input.pointer.button_released(egui::PointerButton::Primary)
                                    }))
                        });
                    if terminal_release_without_map_target {
                        release_cancel = true;
                    }
                    if let Some(scene) = app.scene.as_ref() {
                        scene.clear_hero_ability_preview();
                    }
                }
                if release_cancel {
                    cancel_pending_ability(app);
                }
                if let Some((unit_id, ability_id, target, queued)) = release_cast.take() {
                    let commanded = app.scene.as_ref().is_some_and(|scene| {
                        scene.command_hero_ability(unit_id, &ability_id, target, queued)
                    });
                    if commanded {
                        app.pending_ability = None;
                        app.armed_pointer_ability = None;
                        if let Some(scene) = app.scene.as_ref() {
                            scene.clear_hero_ability_preview();
                        }
                    } else {
                        // Key-up is a terminal input edge.  If the command was
                        // invalidated between preview and dispatch, exit the
                        // authored targeting mode instead of leaving a stale
                        // pending release that can no longer observe key-up.
                        cancel_pending_ability(app);
                    }
                }
                if response.clicked_by(egui::PointerButton::Primary) {
                    if let Some(pending) = app.pending_ability.clone() {
                        if let (Some(scene), Some(pointer)) =
                            (app.scene.as_ref(), response.interact_pointer_pos())
                        {
                            if let Some(target) = scene.map_position_at_screen(
                                rect,
                                pointer,
                                app.camera,
                                app.camera_yaw,
                                app.camera_pitch,
                                app.camera_pan,
                                app.camera_zoom,
                            ) {
                                if scene.command_hero_ability(
                                    pending.unit_id,
                                    &pending.definition.ability_id,
                                    target,
                                    shift,
                                ) {
                                    app.pending_ability = None;
                                }
                            }
                        }
                    } else if let (Some(scene), Some(pointer)) =
                        (app.scene.as_ref(), response.interact_pointer_pos())
                    {
                        if let Some(unit_id) = scene.hero_at_screen(
                            rect,
                            pointer,
                            app.camera,
                            app.camera_yaw,
                            app.camera_pitch,
                            app.camera_pan,
                            app.camera_zoom,
                            None,
                        ) {
                            app.select_gameplay_unit_id(unit_id);
                            app.fog_team = if unit_id <= 5 {
                                hots_replay_core::TEAM_BLUE
                            } else {
                                hots_replay_core::TEAM_RED
                            };
                        }
                    }
                }
                let secondary_clicked = response.clicked_by(egui::PointerButton::Secondary);
                let secondary_held =
                    response.hovered() && ui.input(|input| input.pointer.secondary_down());
                let hold_move_requested = app.hold_right_mouse_move && secondary_held && !shift;
                if !hold_move_requested {
                    app.hold_move_pathing_cell = None;
                }
                let issue_move = secondary_clicked || hold_move_requested;
                if issue_move {
                    if !cancel_pending_ability(app) {
                        let queued = shift && secondary_clicked;
                        if let (Some(scene), Some(unit_id), Some(pointer)) = (
                            app.scene.as_ref(),
                            app.selected_gameplay_unit_id(),
                            response.interact_pointer_pos(),
                        ) {
                            if let Some(target) = scene.map_position_at_screen(
                                rect,
                                pointer,
                                app.camera,
                                app.camera_yaw,
                                app.camera_pitch,
                                app.camera_pan,
                                app.camera_zoom,
                            ) {
                                let target_cell = scene.pathing_cell_at_map_position(target);
                                // A held RMB follows the cursor, but must not
                                // enqueue an A* search every render frame while
                                // the cursor remains inside the same authored
                                // quarter-cell. Clicks, including queued
                                // Shift+RMB clicks, always remain discrete.
                                let changed_cell = target_cell != app.hold_move_pathing_cell;
                                if secondary_clicked || changed_cell {
                                    if scene.command_hero_move(unit_id, target, queued)
                                        && hold_move_requested
                                    {
                                        app.hold_move_pathing_cell = target_cell;
                                    }
                                }
                            }
                        }
                    }
                }
            } else if let Some(scene) = app.scene.as_ref() {
                scene.clear_hero_ability_preview();
            }
            let selected_gameplay_unit_id = app.selected_gameplay_unit_id();
            if let Some(scene) = app.scene.as_ref() {
                scene.paint(
                    ui,
                    rect,
                    app.camera,
                    app.camera_yaw,
                    app.camera_pitch,
                    app.camera_pan,
                    app.camera_zoom,
                    app.show_camps,
                    app.show_game_fog,
                    app.fog_team,
                    app.timeline_seconds,
                    selected_gameplay_unit_id,
                    app.show_bushes,
                    app.render_shadows,
                    app.render_effects,
                    app.performance_preset.frame_interval_ms(true),
                    app.performance_preset.frame_interval_ms(false),
                    ability_preview_overlay.as_ref().map(
                        |(unit_id, ability_id, target, pointer, state, color, label)| {
                            (
                                *unit_id,
                                ability_id.as_str(),
                                *target,
                                *pointer,
                                state,
                                *color,
                                label.as_str(),
                            )
                        },
                    ),
                );
            } else {
                if let Some(status) = app.scene_load_status.as_ref() {
                    paint_loading_state(ui, rect, status, &map_name(app));
                } else {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        app.scene_error
                            .as_deref()
                            .unwrap_or("Сцена карты недоступна"),
                        egui::FontId::proportional(14.0),
                        Color32::from_rgb(220, 225, 230),
                    );
                }
            }
            if app.workspace == Workspace::Replay {
                handle_plan_tools(ui, rect, &response, app);
                paint_plan_marks(ui, rect, app);
            }
            paint_sim_host_markers(ui, rect, app);
            // The scene is a rounded "layer" card on the Mica base.
            kit::round_corners(ui.painter(), rect, 8.0, chrome.base);
            ui.painter().rect_stroke(
                rect,
                8.0,
                Stroke::new(1.0, chrome.stroke),
                egui::StrokeKind::Inside,
            );
            draw_viewport_controls(ui, rect, app);
        });
}

#[cfg(target_os = "android")]
pub fn android_workspace(context: &egui::Context, app: &mut NativeApp) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::from_rgb(5, 8, 11)))
        .show(context, |ui| {
            let available = ui.available_size();
            let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgb(5, 8, 11));

            let multi_touch = ui.input(|input| input.multi_touch());
            if let Some(touch) = multi_touch {
                app.camera_zoom = (app.camera_zoom / touch.zoom_delta.max(0.01)).clamp(0.18, 4.0);
                app.camera_yaw -= touch.rotation_delta;
                apply_screen_pan(app, touch.translation_delta);
            } else if response.dragged_by(egui::PointerButton::Primary) {
                let delta = ui.input(|input| input.pointer.delta());
                apply_screen_pan(app, delta);
            }

            let selected_gameplay_unit_id = app.selected_gameplay_unit_id();
            if let Some(scene) = app.scene.as_ref() {
                scene.paint(
                    ui,
                    rect,
                    app.camera,
                    app.camera_yaw,
                    app.camera_pitch,
                    app.camera_pan,
                    app.camera_zoom,
                    app.show_camps,
                    app.show_game_fog,
                    app.fog_team,
                    app.timeline_seconds,
                    selected_gameplay_unit_id,
                    app.show_bushes,
                    app.render_shadows,
                    app.render_effects,
                    app.performance_preset.frame_interval_ms(true),
                    app.performance_preset.frame_interval_ms(false),
                    None,
                );
            } else if let Some(status) = app.scene_load_status.as_ref() {
                paint_loading_state(ui, rect, status, &map_name(app));
            } else {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    app.scene_error
                        .as_deref()
                        .unwrap_or("Сцена карты недоступна"),
                    egui::FontId::proportional(16.0),
                    Color32::from_rgb(230, 234, 238),
                );
            }

            android_top_controls(ui, rect, app);
            android_camera_presets(ui, rect, app);
            if app.mobile_settings_open {
                android_settings(ui, rect, app);
            }
        });
}

#[cfg(target_os = "android")]
fn apply_screen_pan(app: &mut NativeApp, delta: Vec2) {
    let scale = app.camera_zoom * 0.16;
    if matches!(app.camera, CameraMode::Top | CameraMode::Fit) {
        app.camera_pan.x -= delta.x * scale;
        app.camera_pan.y += delta.y * scale;
    } else {
        let (sin_yaw, cos_yaw) = app.camera_yaw.sin_cos();
        app.camera_pan.x += (-cos_yaw * delta.x - sin_yaw * delta.y) * scale;
        app.camera_pan.y += (-sin_yaw * delta.x + cos_yaw * delta.y) * scale;
    }
}

#[cfg(target_os = "android")]
fn android_top_controls(ui: &mut egui::Ui, rect: Rect, app: &mut NativeApp) {
    egui::Area::new(egui::Id::new("android_top_controls"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_top() + Vec2::new(12.0, 12.0))
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(14, 18, 22, 238))
                .corner_radius(10.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.spacing_mut().interact_size = Vec2::new(48.0, 48.0);
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("android_map_selector")
                            .width((rect.width() * 0.34).clamp(190.0, 360.0))
                            .selected_text(map_name(app))
                            .show_ui(ui, |ui| {
                                ui.spacing_mut().interact_size.y = 48.0;
                                for (index, map) in MAPS.iter().enumerate() {
                                    ui.selectable_value(&mut app.selected_map, index, map.0);
                                }
                            });
                        if ui
                            .add_sized(
                                [48.0, 48.0],
                                egui::Button::new(RichText::new(icons::GEAR).size(24.0))
                                    .selected(app.mobile_settings_open),
                            )
                            .on_hover_text("Настройки сцены")
                            .clicked()
                        {
                            app.mobile_settings_open = !app.mobile_settings_open;
                        }
                    });
                });
        });
}

#[cfg(target_os = "android")]
fn android_camera_presets(ui: &mut egui::Ui, rect: Rect, app: &mut NativeApp) {
    egui::Area::new(egui::Id::new("android_camera_presets"))
        .order(egui::Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-12.0, -12.0))
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(14, 18, 22, 238))
                .corner_radius(10.0)
                .inner_margin(egui::Margin::same(7))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.horizontal(|ui| {
                        for (mode, icon, hint) in [
                            (CameraMode::Fit, icons::FRAME_CORNERS, "Вписать карту"),
                            (CameraMode::Top, icons::TARGET, "Вид сверху"),
                            (CameraMode::Game, icons::GAME_CONTROLLER, "Игровая камера"),
                            (CameraMode::Free, icons::CAMERA_ROTATE, "Свободная камера"),
                        ] {
                            if ui
                                .add_sized(
                                    [50.0, 48.0],
                                    egui::Button::new(RichText::new(icon).size(23.0))
                                        .selected(app.camera == mode),
                                )
                                .on_hover_text(hint)
                                .clicked()
                            {
                                app.set_camera_mode(mode);
                            }
                        }
                    });
                });
        });
    let _ = rect;
}

#[cfg(target_os = "android")]
fn android_settings(ui: &mut egui::Ui, rect: Rect, app: &mut NativeApp) {
    egui::Area::new(egui::Id::new("android_scene_settings"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_top() + Vec2::new(12.0, 78.0))
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(14, 18, 22, 244))
                .stroke(Stroke::new(1.0, Color32::from_rgb(56, 66, 76)))
                .corner_radius(10.0)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_min_width((rect.width() * 0.30).clamp(240.0, 380.0));
                    ui.spacing_mut().interact_size.y = 46.0;
                    ui.label(RichText::new("Сцена").strong().size(17.0));
                    ui.checkbox(&mut app.show_camps, "Показывать кемпы");
                    ui.add(
                        egui::Slider::new(&mut app.timeline_seconds, 0.0..=app.timeline_duration)
                            .text("Время карты"),
                    );
                    if ui
                        .add_sized(
                            [ui.available_width(), 46.0],
                            egui::Button::new(format!(
                                "{}  Сбросить камеру",
                                icons::ARROW_COUNTER_CLOCKWISE
                            )),
                        )
                        .clicked()
                    {
                        app.set_camera_mode(CameraMode::Fit);
                    }
                    ui.label(
                        RichText::new(
                            "1 палец — сдвиг · щипок — масштаб · поворот двумя пальцами — орбита",
                        )
                        .small()
                        .weak(),
                    );
                });
        });
}

fn paint_loading_state(ui: &egui::Ui, rect: Rect, status: &crate::scene::SceneLoadStatus, map: &str) {
    let p = theme::current(ui.ctx());
    let painter = ui.painter_at(rect);
    let card = Rect::from_center_size(rect.center(), Vec2::new(440.0, 132.0));
    painter.add(egui::Shape::Rect(egui::epaint::RectShape::filled(
        card.translate(Vec2::new(0.0, 8.0)).expand(6.0),
        16.0,
        Color32::from_black_alpha(60),
    )));
    painter.rect(
        card,
        12.0,
        p.overlay,
        Stroke::new(1.0, p.stroke_strong),
        egui::StrokeKind::Inside,
    );
    painter.text(
        card.left_top() + Vec2::new(24.0, 22.0),
        Align2::LEFT_TOP,
        map,
        egui::FontId::new(18.0, theme::semibold()),
        p.text,
    );
    painter.text(
        card.left_top() + Vec2::new(24.0, 52.0),
        Align2::LEFT_TOP,
        format!("{} · {:.1} с", status.label, status.elapsed.as_secs_f32()),
        egui::FontId::proportional(13.0),
        p.text_secondary,
    );
    painter.text(
        card.right_top() + Vec2::new(-24.0, 24.0),
        Align2::RIGHT_TOP,
        format!("{:.0}%", (status.progress * 100.0).clamp(0.0, 100.0)),
        egui::FontId::new(14.0, theme::semibold()),
        p.accent,
    );
    let track = Rect::from_min_size(
        card.left_bottom() + Vec2::new(24.0, -34.0),
        Vec2::new(card.width() - 48.0, 6.0),
    );
    painter.rect_filled(track, 3.0, p.control_hover);
    let fill = Rect::from_min_max(
        track.min,
        Pos2::new(
            track.left() + track.width() * status.progress.clamp(0.0, 1.0),
            track.bottom(),
        ),
    );
    painter.rect_filled(fill, 3.0, p.accent);
}

fn normalized_pointer(rect: Rect, position: Pos2) -> Pos2 {
    Pos2::new(
        ((position.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
        ((position.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0),
    )
}

fn viewport_pointer(rect: Rect, position: Pos2) -> Pos2 {
    Pos2::new(
        rect.left() + position.x * rect.width(),
        rect.top() + position.y * rect.height(),
    )
}

/// [сессия sim-host, 2026-12-01] Units of the original simulation's stream (`TANK_FIELD_SIM_HOST`) that the
/// scene does not draw itself: a dot per unit on the terrain (team colour, hollow when dead) and the replay loop.
fn paint_sim_host_markers(ui: &egui::Ui, rect: Rect, app: &NativeApp) {
    let Some(scene) = app.scene.as_ref() else {
        return;
    };
    let Some((replay_loop, markers)) = scene.sim_host_markers() else {
        return;
    };
    let painter = ui.painter_at(rect);
    let mut shown = 0;
    for marker in &markers {
        let Some(point) = scene.map_to_screen(
            rect,
            marker.position,
            app.camera,
            app.camera_yaw,
            app.camera_pitch,
            app.camera_pan,
            app.camera_zoom,
        ) else {
            continue;
        };
        let color = match marker.team {
            Some(0) => Color32::from_rgb(70, 150, 255),
            Some(1) => Color32::from_rgb(255, 85, 75),
            _ => Color32::from_rgb(210, 210, 210),
        };
        if marker.dead {
            painter.circle_stroke(point, 3.5, Stroke::new(1.0, color.gamma_multiply(0.6)));
        } else {
            painter.circle_filled(point, 3.5, color);
            painter.circle_stroke(point, 3.5, Stroke::new(1.0, Color32::from_black_alpha(160)));
        }
        shown += 1;
    }
    if markers.is_empty() {
        return;
    }
    let seconds = replay_loop / 16;
    painter.text(
        rect.left_top() + egui::vec2(14.0, 14.0),
        egui::Align2::LEFT_TOP,
        format!(
            "sim-host: loop {replay_loop} ({}:{:02}), units {} ({} on screen)",
            seconds / 60,
            seconds % 60,
            markers.len(),
            shown
        ),
        egui::FontId::monospace(13.0),
        Color32::from_rgb(235, 235, 235),
    );
}

fn handle_plan_tools(
    _ui: &mut egui::Ui,
    rect: Rect,
    response: &egui::Response,
    app: &mut NativeApp,
) {
    if matches!(app.tool, Tool::Select) {
        app.draft_mark = None;
        return;
    }
    if app.tool == Tool::Erase {
        if response.clicked_by(egui::PointerButton::Primary) {
            if let Some(pointer) = response.interact_pointer_pos() {
                let point = normalized_pointer(rect, pointer);
                if let Some((index, _)) = app
                    .plan_marks
                    .iter()
                    .enumerate()
                    .map(|(index, mark)| (index, mark_distance(mark, point)))
                    .filter(|(_, distance)| *distance < 0.035)
                    .min_by(|left, right| left.1.total_cmp(&right.1))
                {
                    app.plan_marks.remove(index);
                    app.redo_marks.clear();
                    app.undo_depth = app.plan_marks.len();
                    app.redo_depth = 0;
                }
            }
        }
        return;
    }
    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pointer) = response.interact_pointer_pos() {
            let point = normalized_pointer(rect, pointer);
            app.draft_mark = Some(crate::PlanMark {
                tool: app.tool,
                start: point,
                end: point,
            });
        }
    }
    if response.dragged_by(egui::PointerButton::Primary) {
        if let (Some(pointer), Some(mark)) =
            (response.interact_pointer_pos(), app.draft_mark.as_mut())
        {
            mark.end = normalized_pointer(rect, pointer);
        }
    }
    if response.drag_stopped_by(egui::PointerButton::Primary) {
        if let Some(mark) = app.draft_mark.take() {
            if mark.start.distance(mark.end) > 0.006 {
                app.commit_mark(mark);
            }
        }
    }
}

fn paint_plan_marks(ui: &mut egui::Ui, rect: Rect, app: &NativeApp) {
    let painter = ui.painter_at(rect);
    for mark in app.plan_marks.iter().chain(app.draft_mark.iter()) {
        let start = viewport_pointer(rect, mark.start);
        let end = viewport_pointer(rect, mark.end);
        let color = match mark.tool {
            Tool::Move => Color32::from_rgba_unmultiplied(69, 169, 238, 190),
            Tool::Vision => Color32::from_rgba_unmultiplied(90, 211, 185, 135),
            Tool::Zone => Color32::from_rgba_unmultiplied(224, 170, 62, 145),
            _ => Color32::from_rgba_unmultiplied(239, 91, 111, 190),
        };
        let stroke = Stroke::new(2.0, color);
        match mark.tool {
            Tool::Move | Tool::Arrow => painter.arrow(start, end - start, stroke),
            Tool::Line => {
                painter.line_segment([start, end], stroke);
            }
            Tool::Zone | Tool::Vision => {
                let radius = start.distance(end);
                painter.circle_filled(start, radius, color.gamma_multiply(0.16));
                painter.circle_stroke(start, radius, stroke);
            }
            Tool::Select | Tool::Erase => {}
        }
    }
}

fn mark_distance(mark: &crate::PlanMark, point: Pos2) -> f32 {
    if matches!(mark.tool, Tool::Zone | Tool::Vision) {
        return (mark.start.distance(point) - mark.start.distance(mark.end)).abs();
    }
    let segment = mark.end - mark.start;
    let length_sq = segment.length_sq();
    if length_sq <= f32::EPSILON {
        return mark.start.distance(point);
    }
    let t = ((point - mark.start).dot(segment) / length_sq).clamp(0.0, 1.0);
    mark.start.lerp(mark.end, t).distance(point)
}

/// The six views and the zoom, at the edge of the picture.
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

fn draw_viewport_controls(ui: &mut egui::Ui, rect: Rect, app: &mut NativeApp) {
    camera_controls(ui, rect, app);
    let p = palette_of(app);
    if app.workspace == Workspace::Replay {
        egui::Area::new(egui::Id::new("viewport_plan_tools"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(rect.left() + 10.0, rect.top() + 10.0))
            .show(ui.ctx(), |ui| {
                kit::acrylic_frame(&p).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.vertical(|ui| {
                        for (tool, icon, label, key) in REPLAY_TOOLS {
                            if kit::icon_button(ui, icon, app.tool == tool, true, label, Some(key))
                                .clicked()
                            {
                                app.tool = tool;
                            }
                        }
                    });
                });
            });
    }

    // Cast / channel progress, centred above the console like the retail HUD.
    if app.workspace == Workspace::Tactics {
        let active = app
            .scene
            .as_ref()
            .zip(app.selected_gameplay_unit_id())
            .and_then(|(scene, unit_id)| scene.hero_snapshot(unit_id))
            .and_then(|hero| hero.active_ability)
            .filter(|active| active.show_progress);
        if let Some(active) = active {
            let stage = match active.stage {
                AbilityTimingStage::Prep => "подготовка",
                AbilityTimingStage::Cast => "применение",
                AbilityTimingStage::Channel => "поддержание",
                AbilityTimingStage::Outro => "завершение каста",
                AbilityTimingStage::Finish => "завершение",
            };
            egui::Area::new(egui::Id::new("viewport_cast_progress"))
                .order(egui::Order::Foreground)
                .interactable(false)
                .pivot(Align2::CENTER_BOTTOM)
                .fixed_pos(Pos2::new(rect.center().x, rect.bottom() - 64.0))
                .show(ui.ctx(), |ui| {
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(format!("{} · {stage}", active.ability_id))
                                    .size(12.0)
                                    .color(Color32::WHITE),
                            );
                            native_cast_progress(ui, app, active.progress, String::new());
                        });
                    });
                });
        }
    }

    // Targeting status pill.
    if let Some(pending) = app.pending_ability.as_ref() {
        let name = crate::game_ui_catalog::button(&pending.definition.button_id)
            .map(|definition| definition.name.clone())
            .unwrap_or_else(|| pending.definition.button_id.to_string());
        egui::Area::new(egui::Id::new("viewport_targeting_status"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(Pos2::new(rect.center().x, rect.bottom() - 14.0))
            .show(ui.ctx(), |ui| {
                kit::acrylic_frame(&p)
                    .stroke(Stroke::new(1.0, p.accent))
                    .corner_radius(18)
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(RichText::new(icons::CROSSHAIR).size(16.0).color(p.accent));
                            ui.label(kit::semibold(format!("Выбор цели: {name}"), 13.5).color(p.text));
                            kit::key_hint(ui, "ЛКМ", "применить");
                            kit::key_hint(ui, "ПКМ", "отмена");
                            kit::key_hint(ui, "Shift", "в очередь");
                        });
                    });
            });
    }

    if let Some(error) = app.scene_error.clone() {
        egui::Area::new(egui::Id::new("viewport_scene_error"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(Pos2::new(rect.center().x, rect.top() + 14.0))
            .show(ui.ctx(), |ui| {
                ui.set_max_width((rect.width() - 160.0).clamp(280.0, 640.0));
                kit::info_bar(
                    ui,
                    p.danger,
                    icons::WARNING_CIRCLE,
                    "Сцена не загружена",
                    &error,
                );
            });
    } else if let Some(error) = app.engine_error.clone().filter(|_| app.engine_shown) {
        // whatever the engine was wanted for: without this the user would wait for nothing
        egui::Area::new(egui::Id::new("viewport_engine_error"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(Pos2::new(rect.center().x, rect.top() + 14.0))
            .show(ui.ctx(), |ui| {
                ui.set_max_width((rect.width() - 160.0).clamp(280.0, 640.0));
                kit::info_bar(ui, p.danger, icons::WARNING_CIRCLE, "Движок не запустился", &error);
                if kit::button(ui, Some(icons::ARROW_CLOCKWISE), "Попробовать снова", true).clicked() {
                    app.engine_error = None;
                }
            });
    }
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
