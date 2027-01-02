//! A local match starts with the map. Players join or change heroes on the field.
use crate::{
    egui,
    engine_view::Stage,
    ui::{kit, MAPS},
    NativeApp,
};
use egui_phosphor::regular as icons;
use hots_formats::{
    arena, arena::Sides, arena_fight, arena_river, mpq_write::archive, stormmap::MapInfo, stormreplay::LocalLobby,
};
use hots_game_data::map_cache::{cached_map, MORE};
use hots_game_data::{discover_installation, locate_stormmap_slug, map_mod_order, CascAssetStorage, GameInstall, StormMapStorage};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const ARENAS: [(&str, &str); 3] = [("Арена", "tank-field"), ("Река", "tank-river"), ("Арена боёв", "tank-fight")];
pub const DEFAULT: &str = ARENAS[0].1;

/// A map a sandbox can start on: what it is called in the program and on the net, and on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub slug: String,
    pub name: String,
}

#[derive(Default)]
pub struct Setup {
    pub open: bool,
    pub teams: bool,
    pending: Option<String>,
    invitation: String,
    /// An invitation to follow as soon as the engine is there.
    join: Option<String>,
}

/// Every map of the game there is a file of, beside the arenas and the battlegrounds: brawls, missions, sandboxes. Read once, in the background.
static OTHERS: OnceLock<Vec<Field>> = OnceLock::new();
fn look_for_others() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            let _ = OTHERS.get_or_init(others);
        });
    });
}
fn plain(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase()
}
fn map_files() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = std::env::var_os("HOTS_STORMMAP_DIR").map(PathBuf::from).into_iter().collect();
    roots.extend(discover_installation().ok().map(|i| i.root().join("maps")));
    roots.extend(hots_game_data::stormmap::workspace_maps());
    let mut files = Vec::new();
    let mut ahead: Vec<(PathBuf, u8)> = roots.into_iter().map(|root| (root, 0)).collect();
    while let Some((folder, depth)) = ahead.pop() {
        for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                if depth < 6 {
                    ahead.push((path, depth + 1));
                }
            } else if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("stormmap")) {
                files.push(path);
            }
        }
    }
    files
}
fn others() -> Vec<Field> {
    let install = discover_installation().ok();
    let root = install.as_ref().map_or(Path::new("."), |i| i.root());
    let known: Vec<PathBuf> = MAPS.iter().filter_map(|(_, slug)| locate_stormmap_slug(root, slug).ok()).collect();
    let mut found: BTreeMap<String, Field> = MORE.iter().filter(|(slug, _)| cached_map(slug).is_some()).map(|(slug, name)| ((*slug).to_owned(), Field { slug: (*slug).to_owned(), name: (*name).to_owned() })).collect();
    for path in map_files() {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let slug = plain(&stem);
        if known.contains(&path) || slug.is_empty() || field(&slug).is_some() || found.contains_key(&slug) {
            continue;
        }
        let name = title_in_russian(&path).unwrap_or_else(|| stem.replace('.', " "));
        found.insert(slug.clone(), Field { slug, name });
    }
    let mut all: Vec<Field> = found.into_values().collect();
    // Several maps have the same title (a mission and its heroic one): the file's name tells them apart.
    let titles: Vec<String> = all.iter().map(|f| f.name.clone()).chain(MAPS.iter().map(|m| m.0.to_owned())).collect();
    for f in &mut all {
        if titles.iter().filter(|t| **t == f.name).count() > 1 {
            f.name = format!("{} ({})", f.name, f.slug);
        }
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}
/// The title the map itself has for the player's language.
fn title_in_russian(path: &Path) -> Option<String> {
    let map = StormMapStorage::open(path).ok()?;
    let strings = map.read_member("ruRU.StormData\\LocalizedData\\GameStrings.txt").ok()?;
    let text = String::from_utf8_lossy(strings.bytes()).into_owned();
    let title = text.lines().find_map(|line| line.trim_start_matches('\u{feff}').strip_prefix("DocInfo/Name="))?.trim().to_owned();
    (!title.is_empty()).then_some(title)
}

pub fn open(app: &mut NativeApp) {
    app.workspace = crate::Workspace::Tactics;
    app.replay_list_open = false;
    app.training.open = true;
    look_for_others();
}

/// Use the same one-shot request as choosing the Arena in the training window.
#[cfg(feature = "arena-start")]
pub fn start_arena(app: &mut NativeApp) {
    app.training.pending = Some(DEFAULT.to_owned());
}

#[cfg(feature = "arena-start")]
pub fn startup_failed(app: &mut NativeApp, _reason: &str) {
    app.training.pending = None;
}

/// As if this map were chosen in the window.
pub fn begin(app: &mut NativeApp, slug: &str) {
    app.workspace = crate::Workspace::Tactics;
    app.training.pending = Some(slug.to_owned());
}
/// The map that was chosen has not been given to the engine yet.
pub fn is_waiting(training: &Setup) -> bool {
    training.pending.is_some()
}

/// As if the invitation were written into the window and «Войти» pressed.
pub fn join_by(app: &mut NativeApp, invitation: &str) {
    app.training.join = Some(invitation.trim().to_owned());
}

pub fn show(ctx: &egui::Context, app: &mut NativeApp) {
    if app.training.open {
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("training-setup")).show(ctx, |ui| {
            ui.set_width(620_f32.min(ctx.content_rect().width()-54.0).max(240.0));
            ui.set_max_height((ctx.content_rect().height()-60.0).max(170.0));
            let p = kit::pal(ui);
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 7.0);
            ui.horizontal(|ui| {
                ui.label(kit::semibold("Новая тренировка", 21.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cancel = kit::icon_button(ui, icons::X, false, true, "Закрыть", Some("Esc")).clicked();
                });
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Приглашение тренера").size(13.5).color(p.text_secondary));
                ui.add(egui::TextEdit::singleline(&mut app.training.invitation).hint_text("вставьте сюда, чтобы войти в его матч").desired_width((ui.available_width()-110.0).max(80.0)).char_limit(200));
                if kit::button(ui, Some(icons::SIGN_IN), "Войти", true).clicked() && !app.training.invitation.trim().is_empty() {
                    app.training.join = Some(app.training.invitation.trim().to_owned());
                }
            });
            let build=crate::replay_passport::own_build();
            if !crate::engine_ui::has_sandbox(build) {
                ui.label(format!("Для версии {build} песочница недоступна. Смените версию рядом с кнопкой «Играть»."));
                return;
            }
            ui.colored_label(p.text_secondary,if app.engine.as_ref().is_some_and(|e|e.stage==Stage::Running) {
                "Выбор карты начнёт новый матч. Текущая расстановка будет сброшена."
            } else {"Выберите карту. Героев и команды можно менять прямо на поле."});
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height()-170.0).max(120.0)).show(ui,|ui|{
                let own=|all:&[(&str,&str)]| all.iter().map(|&(name,slug)|Field{slug:slug.into(),name:name.into()}).collect::<Vec<_>>();
                let others=OTHERS.get().cloned();
                if others.is_none() { ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)); }
                for (title,items) in [("Арены",own(&ARENAS)),("Поля битвы",own(MAPS)),("Остальные карты",others.unwrap_or_default())] {
                    if items.is_empty() { continue; }
                    ui.add_space(6.0);
                    ui.label(kit::semibold(title,15.0).color(p.accent));
                    let count=if ui.available_width()>=500. {2}else{1};
                    for row in items.chunks(count) {
                        ui.columns(count,|cols| {
                            for (col,Field{name,slug}) in cols.iter_mut().zip(row) {
                                let b=egui::Button::new(kit::semibold(name,14.0)).min_size(egui::vec2(col.available_width(),37.0));
                                if col.add(b).clicked() { app.training.pending=Some(slug.clone()); }
                            }
                        });
                    }
                }
            });
        });
        if cancel || modal.should_close() || app.training.pending.is_some() || app.training.join.is_some() {
            app.training.open = false;
        }
    }
    if let Some(invitation) = app.training.join.clone() {
        if let Some(engine) = app.engine.as_mut().filter(|e| !matches!(e.stage, Stage::Starting | Stage::Opening(_))) {
            app.training.join = None;
            if let Err(message) = crate::engine_room::join(engine, &invitation, ctx) {
                engine.arena.said = Some((message, std::time::Instant::now()));
            }
        }
        ctx.request_repaint();
    }
    if let Some(slug) = app.training.pending.clone() {
        if let Some(engine) = app.engine.as_mut().filter(|e| e.stage != Stage::Starting) {
            app.training.pending = None;
            if let Err(message) = engine.start_field(&slug) {
                engine.error = Some(message);
            } else {
                app.alone.follow_start();
            }
        }
        ctx.request_repaint();
    }
}

/// The grounds the map editor makes from nothing (`hots_map_project::Own`): the name says all there is to know of one.
const OWN: &str = "own-";
/// A ground of the client's own, whose script has what the editor and the trainings ask for (hots-formats, `FOR_THE_EDITOR` of arena.rs).
pub fn has_our_script(slug: &str) -> bool {
    slug.starts_with(OWN) || ARENAS.iter().any(|(_, own)| *own == slug)
}
/// The sets of the ground's textures that such a map can have, read once.
pub fn sets_of_textures() -> Result<&'static [hots_map_catalog::grounds::Set], String> {
    static SETS: OnceLock<Vec<hots_map_catalog::grounds::Set>> = OnceLock::new();
    if SETS.get().is_none() {
        let install = discover_installation().map_err(|why| why.to_string())?;
        let all = hots_map_catalog::grounds::sets(&mut hots_map_catalog::open(&install, &crate::casc_cache_root())?)?;
        let _ = SETS.set(all);
    }
    SETS.get().map(Vec::as_slice).ok_or_else(|| "нет наборов земли".into())
}
fn own_ground(slug: &str) -> Result<arena::Arena, String> {
    let own = hots_map_project::Own::of_slug(slug).ok_or("такой карты не бывает")?;
    let set = sets_of_textures()?.iter().find(|set| set.name == own.set).ok_or_else(|| format!("набора земли {} нет в установленной игре", own.set))?;
    let ground = arena::Ground { set: set.name.clone(), textures: set.textures.clone() };
    let install = discover_installation().map_err(|why| why.to_string())?;
    let loan = hots_map_catalog::load(&install, &crate::portable_state_root(), &crate::casc_cache_root())?.loan;
    Ok(arena::Arena { lent: [loan.actors, loan.models, loan.footprints], ground, floor: own.floor, around: own.around, size: own.whole().map(|side| side as u32), square: own.square().map(|side| side as u32), sides: Some(sides_of(&own, Vec::new())), packs: own.packs, ..Default::default() })
}
pub fn sides_of(own: &hots_map_project::Own, lanes: Vec<Vec<hots_map_project::At>>) -> arena::Sides {
    let real = |at: &hots_map_project::At| at.real().map(|x| x as f32);
    Sides { cores: own.cores.each_ref().map(real), starts: own.starts.each_ref().map(real), lanes: lanes.iter().map(|lane| lane.iter().map(real).collect()).collect() }
}

pub fn field(slug: &str) -> Option<Field> {
    if slug.starts_with(OWN) {
        return hots_map_project::Own::of_slug(slug).map(|_| Field { slug: slug.into(), name: "Своя карта".into() });
    }
    let own = ARENAS.iter().chain(MAPS).find(|f| f.1 == slug).map(|f| Field { slug: f.1.into(), name: f.0.into() });
    own.or_else(|| OTHERS.get()?.iter().find(|f| f.slug == slug).cloned())
}
/// All there are by now, under the titles of the window above.
pub fn fields() -> Vec<(&'static str, Vec<Field>)> {
    look_for_others();
    let own = |all: &[(&str, &str)]| all.iter().map(|&(name, slug)| Field { slug: slug.into(), name: name.into() }).collect::<Vec<_>>();
    vec![("Арены", own(&ARENAS)), ("Поля битвы", own(MAPS)), ("Остальные карты", OTHERS.get().cloned().unwrap_or_default())]
}
/// Waits for the list of the maps' files, when the map is none of the known ones.
pub fn any_field(slug: &str) -> Option<Field> {
    field(slug).or_else(|| OTHERS.get_or_init(others).iter().find(|f| f.slug == slug).cloned())
}

/// All of them, the brawls and missions too; waits for the list of the maps' files.
pub fn every_field() -> Vec<Field> {
    let _ = OTHERS.get_or_init(others);
    fields().into_iter().flat_map(|part| part.1).collect()
}

/// The packages of data the map stands on, in the order the engine loads them (out of the data of the engine's version).
fn packages(build: u32, map: &StormMapStorage) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let install = GameInstall::open(crate::places::data(build).ok_or("Нет данных игры этой сборки")?)?;
    let casc = CascAssetStorage::open(install.root(), &install.build().build_key, crate::casc_cache_root())?;
    Ok(map_mod_order(&casc, map)?)
}

/// Every sandbox begins with the same one.
pub const SEED: u32 = 8421;
/// Where the map's file lies among the engine's maps.
pub fn relative(build: u32, slug: &str) -> String {
    // the name of a ground with many sets of data is too long for a path of Windows (260 letters with the folder)
    if slug.len() > 80 {
        return format!("Heroes/SinglePlayerMaps/tf-{build}-{:016x}.StormMap", content(slug.as_bytes()));
    }
    format!("Heroes/SinglePlayerMaps/tf-{build}-{slug}.StormMap")
}

/// The file each map was written to last in this run: the editor's grounds have names of their own (`LAND`).
static WRITTEN: std::sync::Mutex<std::collections::BTreeMap<String, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
pub fn written(build: u32, slug: &str) -> String {
    WRITTEN.lock().ok().and_then(|written| written.get(slug).cloned()).unwrap_or_else(|| relative(build, slug))
}

/// The engine copies a map once a run and by its name, and one that is open cannot be written over: every ground of the editor's has a name of
/// its own, from what is in the file.
const LAND: &str = "-land-";
fn content(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}
/// The engine has its copy of them by now; another client may be about to open a newer one.
fn forget_old_lands(folder: &Path) {
    const OLD: std::time::Duration = std::time::Duration::from_secs(600);
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_land = file.file_name().to_string_lossy().starts_with("tf-") && file.file_name().to_string_lossy().contains(LAND);
        let is_old = file.metadata().and_then(|data| data.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|passed| passed > OLD));
        if is_land && is_old {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// What is made of a map's members before they are packed: the map editor's ground.
pub type Shape = Box<dyn Fn(&mut Vec<hots_formats::mpq_write::Member>) -> Result<(), String> + Send>;

/// The paint of the ground that was opened last, as its map has it without the editor's work.
static PAINT: std::sync::Mutex<Option<(String, std::sync::Arc<hots_formats::repaint::Paint>)>> = std::sync::Mutex::new(None);
pub fn paint_of(slug: &str) -> Option<std::sync::Arc<hots_formats::repaint::Paint>> {
    PAINT.lock().ok()?.as_ref().filter(|(of, _)| of == slug).map(|(_, paint)| paint.clone())
}
/// Its heights at the corners of the cells, in the parts of a cell the file has, row by row from below, and how many corners a row and a column have.
/// The engine itself answers with the water's surface where there is some.
pub type Bed = ([i32; 2], Vec<i32>);
static BED: std::sync::Mutex<Option<(String, std::sync::Arc<Bed>)>> = std::sync::Mutex::new(None);
pub fn bed_of(slug: &str) -> Option<std::sync::Arc<Bed>> {
    BED.lock().ok()?.as_ref().filter(|(of, _)| of == slug).map(|(_, bed)| bed.clone())
}

/// Which of the heights of the cliffs its corners stand on, in the same order, and the set of textures it is laid with.
pub type Levels = ([i32; 2], Vec<u8>, String);
static LEVELS: std::sync::Mutex<Option<(String, std::sync::Arc<Levels>)>> = std::sync::Mutex::new(None);
pub fn levels_of(slug: &str) -> Option<std::sync::Arc<Levels>> {
    LEVELS.lock().ok()?.as_ref().filter(|(of, _)| of == slug).map(|(_, levels)| levels.clone())
}

/// Those of its members that say where one can walk and what one sees (hots-formats, walk.rs and sight.rs).
type Members = Vec<hots_formats::mpq_write::Member>;
static BASE: std::sync::Mutex<Option<(String, std::sync::Arc<Members>)>> = std::sync::Mutex::new(None);
pub fn base_of(slug: &str) -> Option<std::sync::Arc<Members>> {
    BASE.lock().ok()?.as_ref().filter(|(of, _)| of == slug).map(|(_, base)| base.clone())
}

pub fn prepare(
    folder: &Path,
    build: u32,
    slug: &str,
    title: &str,
    shape: Option<&Shape>,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let mut mods = Vec::new();
    let mut members = match slug {
        "tank-field" => arena::members(&Default::default()),
        "tank-river" => arena_river::members(&Default::default()),
        "tank-fight" => arena_fight::members(),
        own if own.starts_with(OWN) => arena::members(&own_ground(own)?),
        _ => {
            let installation = discover_installation().ok();
            let root = installation
                .as_ref()
                .map(|i| i.root())
                .unwrap_or_else(|| Path::new("."));
            // the file the game itself plays, the same on every computer: whoever comes into a room has to have it too
            let original = if let Some(cached) = cached_map(&plain(slug)) {
                Some(cached)
            } else if MAPS.iter().any(|m| m.1 == slug) {
                locate_stormmap_slug(root, slug).ok()
            } else {
                map_files().into_iter().find(|p| p.file_stem().is_some_and(|stem| plain(&stem.to_string_lossy()) == slug))
            };
            let original = original.ok_or_else(|| {
                format!("Карты «{title}» ещё нет на этом компьютере. Сыграйте на ней один раз в самой игре, она скачает карту, и выберите её здесь снова.")
            })?;
            let original = StormMapStorage::open(original)?;
            mods = packages(build, &original)?;
            training_map(&original)?
        }
    };
    if paint_of(slug).is_none() {
        if let (Ok(paint), Ok(mut last)) = (hots_formats::repaint::Paint::read(&members), PAINT.lock()) {
            *last = Some((slug.to_owned(), std::sync::Arc::new(paint)));
        }
    }
    if bed_of(slug).is_none() {
        if let (Ok(bed), Ok(mut last)) = (hots_formats::reshape::heights(&members), BED.lock()) {
            *last = Some((slug.to_owned(), std::sync::Arc::new(bed)));
        }
    }
    if levels_of(slug).is_none() {
        if let (Ok((size, levels)), Ok(mut last)) = (hots_formats::cliffs::levels(&members), LEVELS.lock()) {
            *last = Some((slug.to_owned(), std::sync::Arc::new((size, levels, hots_formats::cliffs::tiles_of(&members)))));
        }
    }
    if base_of(slug).is_none() {
        let ground = members.iter().filter(|member| hots_formats::walk::is_of_the_ground(&member.name));
        let ground = ground.map(|member| hots_formats::mpq_write::Member { name: member.name.clone(), bytes: member.bytes.clone() }).collect();
        if let Ok(mut last) = BASE.lock() {
            *last = Some((slug.to_owned(), std::sync::Arc::new(ground)));
        }
    }
    if let Some(shape) = shape {
        shape(&mut members)?;
    }
    // the marks of the strong bots; the recordings play on the game's own files
    hots_formats::mind::add(&mut members);
    let source = archive(&[], &members);
    let mut relative = relative(build, slug);
    if shape.is_some() {
        relative = relative.replace(".StormMap", &format!("{LAND}{:016x}.StormMap", content(&source)));
    }
    let path = folder.join("maps").join(&relative);
    let beside = path.parent().unwrap();
    fs::create_dir_all(beside)?;
    if shape.is_some() {
        forget_old_lands(beside);
    }
    fs::write(&path, &source)?;
    if let Ok(mut written) = WRITTEN.lock() {
        written.insert(slug.to_owned(), relative.clone());
    }
    let map = StormMapStorage::from_bytes(path, source)?;
    let header = map.read_member("DocumentHeader")?;
    let checksum = u32::from_le_bytes(
        header
            .bytes()
            .get(28..32)
            .ok_or("Неполный заголовок карты")?
            .try_into()?,
    );
    let info = MapInfo::parse(&map.read_member("MapInfo")?)?;
    // a ground of ours that stands on more than what all maps have
    if hots_map_project::Own::of_slug(slug).is_some_and(|own| !own.packs.is_empty()) {
        mods = packages(build, &map)?;
    }
    let schema = crate::replay_passport::schema()?;
    let lobby = LocalLobby {
        build,
        map: &relative,
        title,
        map_checksum: checksum,
        size: [info.width, info.height],
        seed: SEED,
        hero: "Jaina",
        mods: &mods,
    };
    let file = folder.join(format!("{slug}-{build}.local"));
    fs::write(&file, lobby.encode(&schema)?)?;
    Ok(file)
}

/// The installed map remains untouched. Its terrain, units, start locations and
/// regions belong to this field. Objective scripts do not run in practice.
fn training_map(map: &StormMapStorage) -> Result<Vec<hots_formats::mpq_write::Member>, Box<dyn std::error::Error>> {
    use hots_formats::mpq_write::Member;
    let script = map.read_member("MapScript.galaxy")?;
    let packs = arena::packs_of(map.read_member("DocumentInfo")?.bytes());
    let init = arena::battleground_script(std::str::from_utf8(script.bytes())?, &packs);
    let list = map.read_member("(listfile)")?;
    let mut members = Vec::new();
    for name in std::str::from_utf8(list.bytes())?
        .lines()
        .filter(|n| !n.is_empty())
    {
        if !name.eq_ignore_ascii_case("MapScript.galaxy") {
            members.push(Member {
                name: name.into(),
                bytes: map.read_member(name)?.bytes().to_vec(),
            });
        }
    }
    members.push(Member {
        name: "MapScript.galaxy".into(),
        bytes: init.into_bytes(),
    });
    Ok(members)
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
