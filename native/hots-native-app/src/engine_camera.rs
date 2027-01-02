//! The camera over the engine's picture, led as the one of the client's own scene (ui.rs::workspace, scene.rs::paint): the same six
//! views with their angles, distances and lenses, the same movements. The view goes to the engine (play/camera.rs), which draws from
//! there; the match does not hear of it.

use crate::egui::{self, PointerButton, Rect, Vec2};
use crate::engine_view::Engine;
use crate::{CameraMode, NativeApp};
use hots_play::play::{
    live::Command,
    surface::camera::{Cameras, View},
    surface::person::Person,
};

/// What the client's own camera has no word for.
#[derive(Default)]
pub struct Rig {
    /// Sent last. None: never yet.
    sent: Option<Option<View>>,
    /// The mode the rest belongs to; another one starts anew.
    mode: Option<CameraMode>,
    /// The unit that is followed.
    follow: Option<u32>,
    /// The lens, where the view went on from the game's camera.
    fov: Option<f32>,
    /// ... as long as the space bar is down.
    held: bool,
    /// The game's camera stands where the client says, not where the game has it.
    placed: bool,
    /// The camera goes with the hero (the game's own key for it: L), till it is moved away by hand.
    pub lock: bool,
    /// Where the game's own camera was in the picture before.
    game: Option<[f32; 2]>,
    /// The game's option "mousescrollspeed", as it was when first needed.
    border_speed: Option<f32>,
    /// ... and "keyboardscrollspeed".
    keys_speed: Option<f32>,
    /// At which border of the screen the camera goes in this picture (play/aim.rs, `Points`).
    border: u8,
    /// The places kept by the keys CameraSave0-7: as the game does it (0x658d20), only where the camera looks.
    places: [Option<[f32; 2]>; 8],
    with_him: WithHim,
}
/// The view that goes with the hero, from behind him or out of his eyes: how the player has turned his head, how far off he stands.
struct WithHim {
    yaw: f32,
    pitch: f32,
    distance: f32,
    /// The player turns the head with the mouse, and `yaw` is the world's: from the picture on when it is known where the camera looks, which
    /// begins from behind the hero.
    own: bool,
    pictures: u8,
    /// When the head was turned last.
    turned: f64,
    /// Where the hero was then and when he moved last.
    at: [f32; 2],
    moved: f64,
}
impl Default for WithHim {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: f32::NAN, distance: 9.0, own: false, pictures: 0, turned: f64::NEG_INFINITY, at: [0.0; 2], moved: f64::NEG_INFINITY }
    }
}
/// How far from him the camera may be; nearer than that it is in his head.
const BEHIND: std::ops::RangeInclusive<f32> = 4.0..=26.0;
/// How long the head stays turned when the hero goes on, and how long it takes to look ahead again, in seconds.
const LOOKS_ASIDE: f64 = 1.2;
const LOOKS_AHEAD: f32 = 0.5;
/// So many pictures the engine has to show the hero from behind before the player takes over the head.
const FROM_BEHIND: u8 = 6;
fn person(mode: CameraMode) -> Option<Person> {
    match mode {
        CameraMode::Third => Some(Person::Third),
        CameraMode::First => Some(Person::First),
        _ => None,
    }
}
/// The angle down at which a view begins, and its lens.
fn begins(person: Person) -> (f32, f32) {
    match person {
        Person::Third => (0.34, 0.90),
        Person::First => (0.14, 1.15),
    }
}

impl Rig {
    /// Where the head looks that the player turns himself.
    pub fn looks(&self) -> Option<f32> {
        self.with_him.own.then_some(self.with_him.yaw)
    }
    pub fn border(&self) -> u8 {
        self.border
    }
    pub fn is_free(&self) -> bool {
        matches!(self.sent, Some(Some(_)))
    }
}

/// scene.rs::paint
fn lens(mode: CameraMode) -> f32 {
    match mode {
        CameraMode::Hero => 0.70,
        _ => 0.68,
    }
}
struct Map {
    center: Vec2,
    sides: Vec2,
}
impl Map {
    fn of(cameras: &Cameras) -> Option<Self> {
        let [left, bottom, right, top] = cameras.map.map(|x| x as f32);
        (right > left && top > bottom).then(|| Self { center: Vec2::new(left + right, bottom + top) / 2.0, sides: Vec2::new(right - left, top - bottom) })
    }
    /// Within the map, and within the square a map of one's own keeps the camera in.
    fn kept(&self, pan: Vec2, bounds: Option<[f32; 4]>) -> Vec2 {
        let pan = pan.clamp(-self.sides / 2.0, self.sides / 2.0);
        bounds.map_or(pan, |[left, bottom, right, top]| pan.clamp(Vec2::new(left, bottom) - self.center, Vec2::new(right, top) - self.center))
    }
    fn span(&self) -> f32 {
        self.sides.max_elem()
    }
    /// The distance of a mode at zoom 1.
    fn distance(&self, mode: CameraMode, aspect: f32, fov: f32) -> f32 {
        match mode {
            CameraMode::Hero => self.span() * 0.42,
            // the whole map in the picture, with the margin of scene.rs; there without perspective, here as far as this lens needs
            CameraMode::Top | CameraMode::Fit => (self.sides.y * 0.5).max(self.sides.x * 0.5 / aspect) * 1.035 / (fov * 0.5).tan(),
            CameraMode::Free | CameraMode::Game | CameraMode::Third | CameraMode::First => self.span() * 0.86,
        }
    }
}
/// Farther than this the client's own scene does not go either; nearer it may.
const ZOOM: std::ops::RangeInclusive<f32> = 0.01..=4.0;

/// What of the map the camera sees, as the corners of a piece of it, in the world: the plane at the height it looks at, cut by the sides
/// of the picture. The engine's own sign for it is an upright rectangle (0x7f08d0), which a turned camera has none of.
pub fn footprint(cameras: &Cameras) -> Vec<[f32; 2]> {
    let pose = &cameras.shown;
    let [left, bottom, right, top] = cameras.map.map(|x| x as f32);
    let (sin, cos) = pose.view().yaw.sin_cos();
    let ahead: [f32; 3] = std::array::from_fn(|k| pose.at[k] - pose.eye[k]);
    let across = [cos, sin, 0.0];
    let up = [across[1] * ahead[2] - across[2] * ahead[1], across[2] * ahead[0] - across[0] * ahead[2], across[0] * ahead[1] - across[1] * ahead[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let one = |a: [f32; 3]| a.map(|x| x / dot(a, a).sqrt().max(1e-6));
    let (ahead, up) = (one(ahead), one(up));
    let tall = (pose.fov * 0.5).tan();
    let inside = |side: [f32; 3], reach: f32, at: [f32; 2]| {
        let from = [at[0] - pose.eye[0], at[1] - pose.eye[1], pose.at[2] - pose.eye[2]];
        dot(from, ahead) * reach + dot(from, side)
    };
    let mut piece = vec![[left, bottom], [right, bottom], [right, top], [left, top]];
    let minus = |a: [f32; 3]| a.map(|x| -x);
    for (side, reach) in [(across, tall * pose.aspect), (minus(across), tall * pose.aspect), (up, tall), (minus(up), tall)] {
        let mut kept = Vec::with_capacity(piece.len() + 1);
        for k in 0..piece.len() {
            let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
            let (da, db) = (inside(side, reach, a), inside(side, reach, b));
            if da >= 0.0 {
                kept.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                kept.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        piece = kept;
    }
    piece
}

/// The unit a view of "the hero" is about: the one that is led, or the player's chosen in the client's lists.
fn hero(app: &NativeApp, engine: &Engine) -> Option<u32> {
    let chosen = app.selected_gameplay_unit_id().and_then(|player| crate::engine_ui::hero_of_player(engine, player as u8));
    engine.tactics.unit.map(|(tag, _)| tag).or(chosen)
}

/// From the game's camera to the free one, without a jump.
fn leave_the_game(app: &mut NativeApp, rig: &mut Rig, from: &View, map: &Map, aspect: f32) {
    app.camera = CameraMode::Free;
    (app.camera_yaw, app.camera_pitch) = (from.yaw, from.pitch);
    app.camera_pan = Vec2::from(from.at) - map.center;
    app.camera_zoom = from.distance / map.distance(CameraMode::Free, aspect, from.fov);
    (rig.mode, rig.fov, rig.follow, rig.placed) = (Some(app.camera), Some(from.fov), None, false);
}

pub fn go_on(ui: &egui::Ui, rect: Rect, response: &egui::Response, app: &mut NativeApp) {
    let Some(mut engine) = app.engine.take() else { return };
    let mut rig = std::mem::take(&mut engine.rig);
    rig.border = 0;
    let cameras = engine.shared.talk.cameras();
    if let (Some(map), true) = (Map::of(&cameras), cameras.game.fov > 0.0) {
        let seconds = ui.input(|input| input.stable_dt);
        // one who looks on in a room sees what the coach sees
        #[cfg(all(windows, feature = "engine"))]
        let film = crate::map_editor::filmed(&mut engine).or_else(|| crate::engine_lessons::filmed(&mut engine));
        let view = film.or_else(|| crate::engine_room::eyes(&mut engine, seconds)).map(Some).unwrap_or_else(|| view(ui, rect, response, app, &mut engine, &mut rig, &cameras, &map));
        if rig.sent != Some(view) {
            rig.sent = Some(view);
            engine.send(Command::Camera(view));
        }
    }
    engine.rig = rig;
    app.engine = Some(engine);
}

#[allow(clippy::too_many_arguments)]
fn view(ui: &egui::Ui, rect: Rect, response: &egui::Response, app: &mut NativeApp, engine: &mut Engine, rig: &mut Rig, cameras: &Cameras, map: &Map) -> Option<View> {
    let aspect = rect.width() / rect.height().max(1.0);
    if rig.sent.is_none() {
        app.set_camera_mode(CameraMode::Game); // a match begins with the camera of the game
    }
    if rig.mode != Some(app.camera) {
        *rig = Rig { sent: rig.sent, mode: Some(app.camera), lock: rig.lock, border_speed: rig.border_speed, keys_speed: rig.keys_speed, places: rig.places, with_him: std::mem::take(&mut rig.with_him), ..Default::default() };
        rig.with_him.pitch = f32::NAN;
        if app.camera == CameraMode::Hero {
            rig.follow = hero(app, engine);
        }
    }
    let allowed = !app.alone.busy() && !ui.ctx().wants_keyboard_input() && !crate::engine_keys::capturing(ui.ctx());
    let went_to_a_place = allowed && places(ui, engine, rig, cameras, map);
    if allowed && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F5)) && !went_to_a_place {
        app.set_camera_mode(match app.camera {
            CameraMode::Third => CameraMode::First,
            CameraMode::First => CameraMode::Game,
            _ => CameraMode::Third,
        });
        return rig.sent.flatten();
    }
    if let Some(who) = person(app.camera) {
        // a click on the minimap leads away from him
        if engine.look_at.is_none() {
            if let Some(view) = with_him(ui, response, app, engine, rig, who, cameras) {
                return Some(view);
            }
        }
        app.set_camera_mode(CameraMode::Game);
        rig.mode = Some(app.camera);
    }
    let game = cameras.game.view();
    let shown = cameras.shown.view();
    // The script of the map has taken the player elsewhere at once (`CameraPan` of no time: the mines, the caves, home from the dead). A camera
    // moved by hand goes along, as the game's does; what flies there or walks is no such leap.
    let leap = rig.game.replace(game.at).is_some_and(|was| (Vec2::from(game.at) - Vec2::from(was)).length() > LEAP);
    if leap && app.camera != CameraMode::Fit && engine.look_at.is_none() && rig.follow.is_none() {
        app.camera_pan = Vec2::from(game.at) - map.center;
    }

    let (delta, shift, scroll, touch, space) = ui.input(|input| {
        (input.pointer.delta(), input.modifiers.shift, input.smooth_scroll_delta.y, input.multi_touch(), crate::engine_keys::center_down(input))
    });
    let mut turn = Vec2::ZERO;
    let mut pan = Vec2::ZERO;
    let mut nearer = 1.0;
    if response.hovered() && scroll.abs() > f32::EPSILON {
        nearer *= (scroll * 0.0015).exp();
    }
    if response.dragged_by(PointerButton::Middle) && shift && !engine.map.is_held() {
        turn = Vec2::new(-delta.x * 0.008, delta.y * 0.006);
    } else if !engine.map.is_held() && crate::engine_keys::buttons("CameraPush").into_iter().any(|button| response.dragged_by(button)) {
        pan = delta;
    }
    if let Some(touch) = touch {
        nearer *= touch.zoom_delta.max(0.01);
        turn.x -= touch.rotation_delta;
        pan += touch.translation_delta;
    }

    if app.camera == CameraMode::Game && (nearer != 1.0 || turn != Vec2::ZERO) {
        leave_the_game(app, rig, &View { at: shown.at, ..game }, map, aspect);
    }
    if turn != Vec2::ZERO {
        if matches!(app.camera, CameraMode::Top | CameraMode::Fit) {
            let distance = map.distance(app.camera, aspect, lens(app.camera)) * app.camera_zoom;
            (app.camera, rig.mode) = (CameraMode::Free, Some(CameraMode::Free));
            app.camera_zoom = distance / map.distance(CameraMode::Free, aspect, lens(CameraMode::Free));
            app.camera_yaw = 0.0;
            app.camera_pitch = 1.18;
        }
        app.camera_yaw += turn.x;
        app.camera_pitch = (app.camera_pitch + turn.y).clamp(0.08, 1.54);
    }
    app.camera_zoom = (app.camera_zoom / nearer).clamp(*ZOOM.start(), *ZOOM.end());

    let top = matches!(app.camera, CameraMode::Top | CameraMode::Fit);
    let (yaw, pitch, distance, fov) = if app.camera == CameraMode::Game {
        (game.yaw, game.pitch, game.distance, game.fov)
    } else {
        let fov = rig.fov.unwrap_or(lens(app.camera));
        let (yaw, pitch) = if top { (0.0, std::f32::consts::FRAC_PI_2) } else { (app.camera_yaw, app.camera_pitch) };
        (yaw, pitch, map.distance(app.camera, aspect, fov) * app.camera_zoom, fov)
    };
    let bounds = crate::map_editor::bounds(engine);
    let keys = if !allowed || !(app.alone.on() || engine.tactics.unit.is_some()) { Vec2::ZERO } else { by_the_keys(ui, cameras, rig) };
    // the keys count before the border (0x6ebbd0)
    let border = if !allowed || rig.lock { Vec2::ZERO } else if keys != Vec2::ZERO { keys } else if app.alone.on() { at_the_border(ui, rect, cameras, rig) } else { Vec2::ZERO };
    rig.border = if border == Vec2::ZERO || keys != Vec2::ZERO { 0 } else {
        let part = |way: f32| if way == 0.0 { 1 } else if way > 0.0 { 2 } else { 0 };
        let which = part(-border.y) * 3 + part(border.x); // row by row, without the middle
        if which < 4 { which + 1 } else { which }
    };
    if border != Vec2::ZERO {
        if rig.follow.take().is_some() || (app.camera == CameraMode::Game && !rig.placed) {
            app.camera_pan = Vec2::from(shown.at) - map.center;
        }
        rig.placed = true;
        let (sin, cos) = yaw.sin_cos();
        app.camera_pan += Vec2::new(cos * border.x - sin * border.y, sin * border.x + cos * border.y);
        app.camera_pan = map.kept(app.camera_pan, bounds);
        ui.ctx().request_repaint();
    }
    if pan != Vec2::ZERO {
        rig.lock = false;
        if rig.follow.take().is_some() || (app.camera == CameraMode::Game && !rig.placed) {
            app.camera_pan = Vec2::from(shown.at) - map.center;
        }
        rig.placed = true;
        // the ground in the middle of the picture stays under the pointer
        let scale = 2.0 * distance * (fov * 0.5).tan() / rect.height().max(1.0);
        let (sin, cos) = yaw.sin_cos();
        let (x, y) = (pan.x * scale, pan.y * scale / pitch.sin().max(0.3));
        app.camera_pan += Vec2::new(-cos * x - sin * y, -sin * x + cos * y);
        app.camera_pan = map.kept(app.camera_pan, bounds);
    }
    let follow = allowed && space && app.center_camera_while_space;
    if follow || (allowed && crate::engine_keys::went_down(ui, "CameraCenter")) {
        if let Some(tag) = hero(app, engine) {
            to_unit(app, rig, engine, map, tag);
            if follow {
                rig.held = !rig.lock && app.camera != CameraMode::Hero;
                rig.follow = Some(tag);
            }
        }
    } else if std::mem::take(&mut rig.held) {
        app.camera_pan = Vec2::from(shown.at) - map.center;
        rig.follow = None;
    }
    if rig.lock && !top && engine.look_at.is_none() && engine.focus.is_none() {
        if let Some(tag) = hero(app, engine).filter(|tag| rig.follow != Some(*tag)) {
            to_unit(app, rig, engine, map, tag);
            rig.follow = Some(tag);
        }
    }
    if let Some(at) = engine.look_at.take() {
        rig.lock = false;
        app.camera_pan = Vec2::from(at) - map.center;
        (rig.placed, rig.follow) = (true, None);
    }
    if let Some(tag) = engine.focus.take() {
        to_unit(app, rig, engine, map, tag);
        app.camera_zoom = app.camera_zoom.min(0.28);
    }
    if app.camera == CameraMode::Game && !rig.placed {
        return None;
    }
    if bounds.is_some() && rig.follow.is_none() {
        // wherever it came from: the small map, the beginning of a trial
        app.camera_pan = map.kept(app.camera_pan, bounds);
    }
    Some(View { at: (map.center + app.camera_pan).into(), follow: rig.follow, yaw, pitch, distance, fov, person: None, own: false })
}
/// From behind the hero or out of his eyes (play/person.rs goes after him and turns with him): the mouse with its middle button down
/// turns the head, the wheel comes nearer, up to his eyes, and back. When he goes on, the look goes ahead again by itself.
/// A hero that is led is another matter (engine_walk.rs): there the head goes with the mouse alone and stays where it was turned to.
/// None: there is nobody to go with.
fn with_him(ui: &egui::Ui, response: &egui::Response, app: &mut NativeApp, engine: &mut Engine, rig: &mut Rig, who: Person, cameras: &Cameras) -> Option<View> {
    let of_the_list = |engine: &Engine| (1..=10).find_map(|player| crate::engine_ui::hero_of_player(engine, player));
    let there = |engine: &Engine, tag: u32| engine.seen().units.iter().find(|unit| unit.tag == tag).map(|unit| unit.at);
    // the one that was followed stays while he is there: a hero that is dead is seen where he fell
    let tag = engine.focus.take().or_else(|| hero(app, engine)).filter(|tag| there(engine, *tag).is_some()).or(rig.follow).or_else(|| of_the_list(engine))?;
    rig.follow = Some(tag);
    let (delta, scroll, seconds, now) = ui.input(|input| (input.pointer.delta(), input.smooth_scroll_delta.y, input.stable_dt.min(0.1), input.time));
    let (pitch, fov) = begins(who);
    let him = &mut rig.with_him;
    if him.pitch.is_nan() {
        (him.yaw, him.pitch) = (if him.own { him.yaw } else { 0.0 }, pitch); // from one view of a person to the other the look stays
    }
    let at = there(engine, tag).unwrap_or(him.at);
    if at != him.at {
        (him.at, him.moved) = (at, now);
    }
    let leads = engine.tactics.walk.leads;
    him.pictures = if leads { him.pictures.saturating_add(1) } else { 0 };
    if leads && !him.own && him.pictures > FROM_BEHIND {
        (him.own, him.yaw) = (true, cameras.shown.view().yaw);
    } else if !leads && std::mem::take(&mut him.own) {
        him.yaw = 0.0;
    }
    if him.own {
        if engine.tactics.walk.mouse {
            let by = crate::engine_walk::turned(ui);
            him.yaw = (him.yaw - by.x).rem_euclid(std::f32::consts::TAU);
            him.pitch = (him.pitch + by.y).clamp(if who == Person::First { -1.2 } else { -0.15 }, 1.45);
        }
    } else if response.dragged_by(PointerButton::Middle) {
        him.yaw -= delta.x * 0.006;
        him.pitch = (him.pitch + delta.y * 0.005).clamp(if who == Person::First { -0.9 } else { -0.15 }, 1.45);
        him.turned = now;
    } else if now - him.turned > LOOKS_ASIDE && now - him.moved < 0.3 {
        let left = (-seconds * 2.3 / LOOKS_AHEAD).exp();
        him.yaw = ((him.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * left;
        him.pitch = pitch + (him.pitch - pitch) * left;
    }
    if (response.hovered() || engine.tactics.walk.mouse) && scroll.abs() > f32::EPSILON {
        match who {
            Person::Third if him.distance <= *BEHIND.start() && scroll > 0.0 => app.camera = CameraMode::First,
            Person::Third => him.distance = (him.distance * (-scroll * 0.0025).exp()).clamp(*BEHIND.start(), *BEHIND.end()),
            Person::First if scroll < 0.0 => {
                him.distance = *BEHIND.start() * 1.2;
                app.camera = CameraMode::Third;
            }
            Person::First => {}
        }
    }
    ui.ctx().request_repaint();
    Some(View { at, follow: Some(tag), yaw: him.yaw, pitch: him.pitch, distance: him.distance, fov, person: Some(who), own: him.own })
}
/// How far the camera goes in this picture while the pointer stands at the border of the screen: right, up; in the world. As the game
/// does it (0x6eaa00 takes the border, 0x6ebbd0 goes): as fast as the camera's data say, by the user's option from 1 to 100, at first 50
/// (0x179860). The data's time to get faster and slower is 0 for a camera that follows nobody.
fn at_the_border(ui: &egui::Ui, rect: Rect, cameras: &Cameras, rig: &mut Rig) -> Vec2 {
    let scroll = &cameras.scroll;
    let scale = ui.ctx().pixels_per_point();
    let (at, seconds, focused) = ui.input(|input| (input.pointer.latest_pos(), input.unstable_dt.min(0.1), input.focused));
    let Some(at) = at.filter(|_| focused) else { return Vec2::ZERO };
    let speed = *rig.border_speed.get_or_insert_with(|| crate::engine_play::setting("mousescrollspeed").and_then(|value| value.parse().ok()).unwrap_or(50.0));
    let (at, sides) = ((at - rect.min) * scale, rect.size() * scale);
    let way = |at: f32, side: f32, border: u8| f32::from(u8::from(at >= side - f32::from(border))) - f32::from(u8::from(at < f32::from(border)));
    goes(cameras, Vec2::new(way(at.x, sides.x, scroll.border[0]), -way(at.y, sides.y, scroll.border[1])), speed, seconds)
}
/// The same by the keys (0x6ea300 takes them), which have a speed of their own: "keyboardscrollspeed", at first 20 (0x179320).
fn by_the_keys(ui: &egui::Ui, cameras: &Cameras, rig: &mut Rig) -> Vec2 {
    let (ways, seconds) = ui.input(|input| {
        let is = |name| f32::from(u8::from(input.focused && crate::engine_keys::held(input, name)));
        (["CameraMoveRight", "CameraMoveLeft", "CameraMoveUp", "CameraMoveDown"].map(is), input.unstable_dt.min(0.1))
    });
    let step = Vec2::new(ways[0] - ways[1], ways[2] - ways[3]);
    if step == Vec2::ZERO {
        return Vec2::ZERO;
    }
    let speed = *rig.keys_speed.get_or_insert_with(|| crate::engine_play::setting("keyboardscrollspeed").and_then(|value| value.parse().ok()).unwrap_or(20.0));
    goes(cameras, step, speed, seconds)
}
/// The keys of the kept places. True: the camera has gone to one. A place that is not on this map is none.
fn places(ui: &egui::Ui, engine: &mut Engine, rig: &mut Rig, cameras: &Cameras, map: &Map) -> bool {
    const SAVE: [&str; 8] = ["CameraSave0", "CameraSave1", "CameraSave2", "CameraSave3", "CameraSave4", "CameraSave5", "CameraSave6", "CameraSave7"];
    const VIEW: [&str; 8] = ["CameraView0", "CameraView1", "CameraView2", "CameraView3", "CameraView4", "CameraView5", "CameraView6", "CameraView7"];
    // with Shift there are others: those come first
    if let Some(k) = SAVE.iter().rposition(|name| crate::engine_keys::went_down(ui, name)) {
        rig.places[k] = Some(cameras.shown.view().at);
        return false;
    }
    let at = VIEW.iter().rposition(|name| crate::engine_keys::went_down(ui, name)).and_then(|k| rig.places[k]);
    let at = at.filter(|at| map.kept(Vec2::from(*at) - map.center, None) == Vec2::from(*at) - map.center);
    if at.is_some() {
        engine.look_at = at;
    }
    at.is_some()
}
fn goes(cameras: &Cameras, step: Vec2, speed: f32, seconds: f32) -> Vec2 {
    let scroll = &cameras.scroll;
    let far = scroll.rate * speed.clamp(1.0, 100.0) * 0.01 * seconds;
    Vec2::new((step.x * far).clamp(-scroll.most, scroll.most), (step.y * far * scroll.upwards).clamp(-scroll.most * scroll.upwards, scroll.most * scroll.upwards))
}
/// In one picture so many cells at once: farther than any hero leaps.
const LEAP: f32 = 24.0;
/// Over this unit now; a view that follows goes on following.
fn to_unit(app: &mut NativeApp, rig: &mut Rig, engine: &Engine, map: &Map, tag: u32) {
    let Some(at) = engine.seen().units.iter().find(|unit| unit.tag == tag).map(|unit| unit.at) else { return };
    app.camera_pan = Vec2::from(at) - map.center;
    rig.placed = true;
    if app.camera == CameraMode::Hero {
        rig.follow = Some(tag);
    }
}

pub fn restore_game(app: &mut NativeApp) {
    app.set_camera_mode(CameraMode::Game);
    if let Some(engine) = &mut app.engine {
        engine.rig.mode = None;
        engine.rig.lock = false;
        engine.look_at = None;
        engine.focus = None;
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
