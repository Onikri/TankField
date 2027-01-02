//! Animations of one's own: the files (`*.tfanim`, play/clip.rs) in the user's folder, their keys, and the window where they are taken in from
//! Blender and other programs, tried on the led hero and given keys. What plays them is the engine (`Command::Animate`, play/anim.rs).
pub mod dialog;
mod gltf;

use crate::egui::{self, Align2, Pos2, RichText, Vec2};
use crate::engine_keys::{self, Whose};
use crate::engine_ui;
use crate::engine_view::{Engine, Stage};
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use hots_play::play::anim::{self, Clip, Skeleton, ENDING};
use hots_play::play::live::{Command, Target};
use hots_play::play::surface::look::{Answer, Ask};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

/// One of the folder.
#[derive(Clone)]
pub struct Entry {
    /// The file's name without its ending: so it is called everywhere.
    pub name: String,
    pub model: String,
    pub seconds: f32,
    again: bool,
    stays: bool,
    /// The bones it moves; where one stands in its parent when that never changes.
    bones: Vec<(String, Option<[f32; 3]>)>,
    written: SystemTime,
}
impl Entry {
    /// How much of it this skeleton has: the bones of the name, and as long as they were. The heroes share many names, but hardly any lengths: of the
    /// dances' bones another hero has a third at the most, though of the names up to three quarters.
    fn kin(&self, skeleton: &Skeleton) -> f32 {
        let length = |v: [f32; 3]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
        let is_there = |(name, place): &&(String, Option<[f32; 3]>)| {
            skeleton.bones.iter().find(|bone| bone.name.eq_ignore_ascii_case(name)).is_some_and(|bone| match (place, bone.rest) {
                (Some(own), Some(rest)) => length(std::array::from_fn(|k| own[k] - rest.place[k])) < 0.02 + 0.1 * length(*own),
                _ => true,
            })
        };
        self.bones.iter().filter(is_there).count() as f32 / self.bones.len().max(1) as f32
    }
    pub fn fits(&self, skeleton: &Skeleton) -> bool {
        self.kin(skeleton) >= 0.5
    }
}
/// A key was pressed: which of its animations is this hero's, and does it play already?
struct Wish {
    unit: u32,
    names: Vec<String>,
    skeleton: u64,
    animated: u64,
    /// The answers: each is told once.
    model: Option<Option<Skeleton>>,
    playing: Option<Vec<(u32, String)>>,
}
impl Wish {
    fn new(engine: &Engine, unit: u32, names: Vec<String>) -> Self {
        Self { unit, names, skeleton: engine.ask(Ask::Skeleton(unit)), animated: engine.ask(Ask::Animated), model: None, playing: None }
    }
}
type Taken = Result<Vec<Clip>, String>;
#[derive(Default)]
pub struct Animations {
    pub open: bool,
    helps: bool,
    all: Vec<Entry>,
    looked_at: Option<Instant>,
    /// Of the unit that is led.
    skeleton: Option<(u32, Skeleton)>,
    skeleton_asked: Option<(u32, u64)>,
    playing: Vec<(u32, String)>,
    playing_asked: Option<u64>,
    wishes: Vec<Wish>,
    chosen: Option<Receiver<Vec<PathBuf>>>,
    /// Files that wait for the skeleton, and those that are being read.
    to_read: Vec<PathBuf>,
    reads: Option<Receiver<Taken>>,
    to_export: Option<Option<String>>,
    renames: Option<(String, String)>,
    to_delete: Option<String>,
    said: Option<(String, bool)>,
}
impl Animations {
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.open, "files": self.all.iter().map(|one| &one.name).collect::<Vec<_>>(), "playing": self.playing, "said": self.said.as_ref().map(|said| &said.0),
            "skeleton": self.skeleton.as_ref().map(|(unit, s)| serde_json::json!({"unit": unit, "model": s.model, "bones": s.bones.len(), "off": s.off})),
        })
    }
    fn say(&mut self, what: impl Into<String>, good: bool) {
        self.said = Some((what.into(), good));
    }
}

pub fn folder() -> PathBuf {
    crate::portable_state_root().join("animations")
}
fn path_of(name: &str) -> PathBuf {
    folder().join(format!("{name}.{ENDING}"))
}
/// What comes with the program: the dances of tools/dance (clips.py makes the files).
const GIVEN: [(&str, &[u8]); 5] = [
    ("Танец Трейсер", include_bytes!("../../dances/Танец Трейсер.tfanim")),
    ("Танец Гэндзи", include_bytes!("../../dances/Танец Гэндзи.tfanim")),
    ("Танец Сильваны", include_bytes!("../../dances/Танец Сильваны.tfanim")),
    ("Танец Ирель", include_bytes!("../../dances/Танец Ирель.tfanim")),
    ("Танец Вайтмейн", include_bytes!("../../dances/Танец Вайтмейн.tfanim")),
];
/// Each is put into the user's folder once and is his from then on: what he deletes or renames does not come back.
pub fn give() {
    let list = folder().join("given.txt");
    let mut given: Vec<String> = std::fs::read_to_string(&list).unwrap_or_default().lines().map(str::to_owned).collect();
    let before = given.len();
    for (name, bytes) in GIVEN {
        if given.iter().any(|one| one == name) {
            continue;
        }
        let there = path_of(name).exists() || std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(path_of(name), bytes)).is_ok();
        if there {
            given.push(name.to_owned());
        }
    }
    if given.len() > before {
        let _ = std::fs::write(&list, given.join("\n") + "\n");
    }
}
/// All that lie in the folder; what has not changed since `known` is not read again.
fn look(known: Vec<Entry>) -> Vec<Entry> {
    let files = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|file| file.path());
    let mut all: Vec<Entry> = files.filter(|file| file.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(ENDING))).filter_map(|file| {
        let (name, written) = (file.file_stem()?.to_string_lossy().into_owned(), file.metadata().ok()?.modified().ok()?);
        if let Some(same) = known.iter().find(|one| one.name == name && one.written == written) {
            return Some(same.clone());
        }
        let clip = Clip::read(&std::fs::read(&file).ok()?).ok()?;
        Some(Entry { name, seconds: clip.seconds(), again: clip.again, stays: clip.stays, bones: clip.tracks.iter().map(|track| (track.bone.clone(), (track.place.len() == 1).then(|| track.place[0]))).collect(), model: clip.model, written })
    }).collect();
    all.sort_by_key(|one| one.name.to_lowercase());
    all
}
pub fn names() -> Vec<String> {
    look(Vec::new()).into_iter().map(|one| one.name).collect()
}
fn clean(wish: &str) -> String {
    let name: String = wish.chars().map(|c| if "\\/:*?\"<>|=#".contains(c) || c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.trim_matches('.').trim().chars().take(60).collect();
    if anim::may_be_a_name(&name) { name } else { "Анимация".to_owned() }
}
/// A name that no other has yet.
fn good_name(wish: &str) -> String {
    let name = clean(wish);
    (1..).map(|k| if k == 1 { name.clone() } else { format!("{name} {k}") }).find(|name| !path_of(name).exists()).unwrap_or(name)
}
fn keep(clip: &Clip, name: &str) -> Result<(), String> {
    let new = path_of(name).with_extension("new");
    std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&new, clip.write())).and_then(|()| std::fs::rename(&new, path_of(name))).map_err(|why| why.to_string())
}
/// The same movement anew, from Blender once more: it takes the place of the one before, with its key and how it is played. That one stays beside
/// it as `NAME.tfanim.old`. None: there is no such one, or it is for another model.
fn renewed(clip: &mut Clip) -> Option<Result<String, String>> {
    let name = clean(&clip.title);
    let before = std::fs::read(path_of(&name)).ok()?;
    let old = Clip::read(&before).ok().filter(|old| old.model == clip.model)?;
    (clip.again, clip.stays) = (old.again, old.stays);
    let aside = std::fs::write(folder().join(format!("{name}.{ENDING}.old")), before).map_err(|why| why.to_string());
    Some(aside.and_then(|()| keep(clip, &name)).map(|()| name))
}
fn change(name: &str, how: impl FnOnce(&mut Clip)) -> Result<(), String> {
    let mut clip = Clip::read(&std::fs::read(path_of(name)).map_err(|why| why.to_string())?)?;
    how(&mut clip);
    keep(&clip, name)
}
/// "storm_hero_tracer_base" is of no use to the user: the hero's part of it.
fn short(model: &str) -> String {
    let plain = model.trim_start_matches("storm_").trim_start_matches("hero_").trim_end_matches("_base").replace('_', " ");
    let mut letters = plain.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

// ---- playing
/// This unit plays it from now on; an empty name: it stops.
pub fn play(engine: &mut Engine, unit: u32, name: &str) {
    let goes_on = engine.animations.all.iter().any(|one| one.name == name && one.stays);
    if !name.is_empty() && !goes_on {
        engine.send(Command::Order { units: vec![unit], ability: "stop".to_owned(), index: 0, target: Target::None, queued: false });
    }
    engine.send(Command::Animate { unit, name: name.to_owned() });
}
/// The keys of this picture, after `engine_keys::pressed`.
pub fn keys(engine: &mut Engine) {
    let names = engine_keys::called(Whose::Animation);
    let Some((unit, _)) = engine.tactics.unit.filter(|_| engine.sandbox && !names.is_empty()) else { return };
    let wish = Wish::new(engine, unit, names);
    engine.animations.wishes.push(wish);
}
fn fulfil(engine: &mut Engine, wish: &Wish, skeleton: Option<&Skeleton>, playing: &[(u32, String)]) {
    if let Some((unit, _)) = playing.iter().find(|(unit, name)| *unit == wish.unit && wish.names.contains(name)) {
        return play(engine, *unit, "");
    }
    // one key may be of several heroes' animations: the one that is most this one's
    let kin = |name: &String| {
        let entry = engine.animations.all.iter().find(|one| one.name == *name);
        entry.zip(skeleton).map_or(1.0, |(one, skeleton)| one.kin(skeleton))
    };
    let best = wish.names.iter().map(|name| (kin(name), name)).max_by(|a, b| a.0.total_cmp(&b.0));
    match best {
        Some((kin, name)) if kin >= 0.5 => play(engine, wish.unit, &name.clone()),
        Some((_, name)) => {
            let why = format!("Это анимация другого героя: {name}");
            engine.refused = Some((why.clone(), Instant::now()));
            engine.animations.say(why, false);
        }
        None => {}
    }
}
/// Every picture while a match runs.
pub fn go_on(engine: &mut Engine) {
    if engine.animations.looked_at.is_none_or(|at| engine.animations.open && at.elapsed() > Duration::from_secs(2)) {
        engine.animations.all = look(std::mem::take(&mut engine.animations.all));
        engine.animations.looked_at = Some(Instant::now());
    }
    for mut wish in std::mem::take(&mut engine.animations.wishes) {
        if let Some(Answer::Skeleton(skeleton)) = engine.told(wish.skeleton) {
            wish.model = Some(skeleton);
        }
        if let Some(Answer::Animated(playing)) = engine.told(wish.animated) {
            wish.playing = Some(playing);
        }
        match (&wish.model, &wish.playing) {
            (Some(model), Some(playing)) => fulfil(engine, &wish, model.as_ref(), playing),
            _ => engine.animations.wishes.push(wish),
        }
    }
    let led = engine.tactics.unit.map(|(tag, _)| tag);
    if let Some((unit, ask)) = engine.animations.skeleton_asked {
        if let Some(answer) = engine.told(ask) {
            engine.animations.skeleton_asked = None;
            if let Answer::Skeleton(Some(skeleton)) = answer {
                engine.animations.skeleton = Some((unit, skeleton));
            }
        }
    }
    let busy = engine.animations.open || !engine.animations.to_read.is_empty() || engine.animations.to_export.is_some();
    if !busy {
        return;
    }
    if engine.animations.skeleton_asked.is_none() && engine.animations.skeleton.as_ref().map(|known| known.0) != led {
        engine.animations.skeleton = None;
        engine.animations.skeleton_asked = led.map(|unit| (unit, engine.ask(Ask::Skeleton(unit))));
    }
    match engine.animations.playing_asked {
        None => engine.animations.playing_asked = Some(engine.ask(Ask::Animated)),
        Some(ask) => {
            if let Some(answer) = engine.told(ask) {
                engine.animations.playing_asked = None;
                if let Answer::Animated(playing) = answer {
                    engine.animations.playing = playing;
                }
            }
        }
    }
    let animations = &mut engine.animations;
    if let Some(told) = animations.chosen.as_ref().map(Receiver::try_recv) {
        match told {
            Ok(files) => animations.to_read.extend(files),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => animations.chosen = None,
        }
    }
    match animations.reads.as_ref().map(Receiver::try_recv) {
        Some(Ok(told)) => {
            animations.reads = None;
            taken(animations, told);
        }
        Some(Err(TryRecvError::Disconnected)) => animations.reads = None,
        Some(Err(TryRecvError::Empty)) => {}
        None => read_next(animations),
    }
    export(animations);
}
fn taken(animations: &mut Animations, told: Taken) {
    let (mut names, mut anew) = (Vec::new(), Vec::new());
    match told {
        Err(why) => return animations.say(why, false),
        Ok(clips) => {
            for mut clip in clips {
                match renewed(&mut clip) {
                    Some(Ok(name)) => {
                        anew.push(name);
                        continue;
                    }
                    Some(Err(why)) => return animations.say(format!("Анимация не сохранилась: {why}"), false),
                    None => {}
                }
                let name = good_name(&clip.title);
                match keep(&clip, &name) {
                    Ok(()) => names.push(name),
                    Err(why) => return animations.say(format!("Анимация не сохранилась: {why}"), false),
                }
            }
        }
    }
    animations.looked_at = None;
    let added = (!names.is_empty()).then(|| format!("Добавлено: {}. Назначьте клавишу", names.join(", ")));
    let renewed = (!anew.is_empty()).then(|| format!("Обновлено: {}", anew.join(", ")));
    animations.say([added, renewed].into_iter().flatten().collect::<Vec<_>>().join(". "), true);
}
/// The next file of those that are to be taken in, on a thread of its own.
fn read_next(animations: &mut Animations) {
    let Some(file) = animations.to_read.first().cloned() else { return };
    let ending = file.extension().map(|ending| ending.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let skeleton = animations.skeleton.as_ref().map(|known| known.1.clone());
    if ending != ENDING && skeleton.is_none() {
        if animations.skeleton_asked.is_none() {
            animations.to_read.clear();
            animations.say("Сначала возьмите под управление героя, для которого сделана анимация: по его костям она и ляжет", false);
        }
        return;
    }
    animations.to_read.remove(0);
    let (to, from) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let skeleton = skeleton.unwrap_or_default();
        let told = match ending.as_str() {
            ENDING => std::fs::read(&file).map_err(|why| why.to_string()).and_then(|bytes| Clip::read(&bytes).map_err(|_| "Файл повреждён".to_owned())).map(|mut clip| {
                clip.title = file.file_stem().map_or(clip.title, |name| name.to_string_lossy().into_owned());
                vec![clip]
            }),
            "glb" | "gltf" => gltf::read(&file, &skeleton),
            "pose" => gltf::read_pose(&file, &skeleton).map(|clip| vec![clip]),
            "fbx" | "blend" | "bvh" => Err("Этот файл нужен в другом виде. В Blender: File, Export, glTF 2.0 (.glb)".to_owned()),
            _ => Err("Подходят файлы .glb, .gltf и .tfanim".to_owned()),
        };
        let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let _ = to.send(told.map_err(|why| format!("{name}: {why}")));
    });
    animations.reads = Some(from);
}
/// The skeleton of the led hero for Blender, with an animation or without.
fn export(animations: &mut Animations) {
    let Some(name) = animations.to_export.clone() else { return };
    let Some((_, skeleton)) = &animations.skeleton else {
        if animations.skeleton_asked.is_none() {
            animations.to_export = None;
            animations.say("Сначала возьмите героя под управление", false);
        }
        return;
    };
    animations.to_export = None;
    let clip = name.as_deref().and_then(|name| Clip::read(&std::fs::read(path_of(name)).ok()?).ok());
    let file = folder().join("blender").join(format!("{}.glb", name.unwrap_or_else(|| skeleton.model.clone())));
    let written = std::fs::create_dir_all(folder().join("blender")).and_then(|()| std::fs::write(&file, gltf::write(skeleton, clip.as_ref())));
    match written {
        Ok(()) => {
            show_in_folder(&file);
            animations.say(format!("Готов файл {}", file.file_name().unwrap_or_default().to_string_lossy()), true);
        }
        Err(why) => animations.say(why.to_string(), false),
    }
}
/// Not in a trial: it would open windows on the user's desktop.
pub fn show_in_folder(file: &Path) {
    if std::env::var_os("TANK_FIELD_AUTOMATION").is_none() {
        let _ = std::process::Command::new("explorer").arg("/select,").arg(file).spawn();
    }
}

// ---- the window
pub fn button(ui: &mut egui::Ui, engine: &mut Engine) {
    if kit::icon_button(ui, icons::PERSON_SIMPLE_RUN, engine.animations.open, true, "Свои анимации", None).clicked() {
        engine.animations.open ^= true;
    }
}
pub fn window(context: &egui::Context, app: &mut NativeApp) {
    let Some(engine) = app.engine.as_mut().filter(|engine| engine.animations.open && engine.stage == Stage::Running) else { return };
    let dropped: Vec<PathBuf> = context.input(|input| input.raw.dropped_files.iter().filter_map(|file| file.path.clone()).collect());
    engine.animations.to_read.extend(dropped);
    context.request_repaint_after(Duration::from_millis(100));
    let mut open = true;
    kit::window(egui_phosphor::regular::PERSON_SIMPLE_RUN, "Свои анимации", "own animations").open(&mut open).resizable(false).default_width(560.0).default_pos(Pos2::new(384.0, 150.0)).show(context, |ui| {
        ui.set_width(560.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        body(ui, engine);
    });
    engine.animations.open = open;
    let hovers = context.input(|input| !input.raw.hovered_files.is_empty());
    if hovers {
        let p = app.theme.palette();
        egui::Area::new(egui::Id::new("own animations drop")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(context, |ui| {
            kit::acrylic_frame(&p).inner_margin(24.0).show(ui, |ui| ui.label(kit::semibold("Отпустите, чтобы добавить анимацию", 18.0).color(p.text)));
        });
    }
}
fn body(ui: &mut egui::Ui, engine: &mut Engine) {
    let p = kit::pal(ui);
    let unit = engine.tactics.unit.map(|(tag, _)| tag).filter(|_| engine.sandbox);
    let player = engine.tactics.player;
    let named = engine.lessons.match_.names.get(usize::from(player)).filter(|name| !name.is_empty()).cloned();
    let model = engine.animations.skeleton.as_ref().map(|known| named.unwrap_or_else(|| short(&known.1.model)));
    ui.label(RichText::new(match (&model, unit) {
        (Some(model), Some(_)) => format!("Герой под управлением: {model}. Клавиша запускает анимацию и останавливает её"),
        (_, None) => "Возьмите героя под управление в песочнице, чтобы запускать анимации".to_owned(),
        _ => "Читаю модель героя…".to_owned(),
    }).size(13.0).color(p.text_secondary));
    if let Some(tag) = unit {
        let mut on = anim::handhold::enabled(tag);
        if ui.checkbox(&mut on, "Интерактивные анимации · За руку и объятия").changed() {
            anim::handhold::enable(tag, on);
        }
        ui.label(RichText::new("Включите у обоих героев. Рядом они возьмутся за руки, а при встрече лицом к лицу обнимутся. Чтобы отпустить друг друга, отойдите.").size(13.0).color(p.text_secondary));
        ui.label(RichText::new("Маев и Иллидан · Малфурион и Тиранда · Джайна и Артас · Ауриэль и Тираэль").size(12.0).color(p.text_secondary));
    }
    ui.horizontal(|ui| {
        let waits = engine.animations.chosen.is_some();
        ui.add_enabled_ui(!waits, |ui| {
            if kit::button(ui, Some(icons::PLUS), "Добавить", true).on_hover_text("Файл .glb из Blender или готовый .tfanim. Его можно и просто перетащить в окно").clicked() {
                engine.animations.chosen = Some(dialog::choose("Добавить анимацию", "Анимации", "*.glb;*.gltf;*.tfanim;*.pose"));
            }
        });
        ui.add_enabled_ui(unit.is_some(), |ui| {
            if kit::button(ui, Some(icons::BONE), "Скелет для Blender", false).on_hover_text("Файл с костями героя: по нему делают анимацию").clicked() {
                engine.animations.to_export = Some(None);
            }
        });
        if kit::icon_button(ui, icons::FOLDER_OPEN, false, true, "Папка с анимациями", None).clicked() {
            let _ = std::fs::create_dir_all(folder());
            let _ = std::process::Command::new("explorer").arg(folder()).spawn();
        }
        if kit::icon_button(ui, icons::QUESTION, engine.animations.helps, true, "Как сделать свою анимацию", None).clicked() {
            engine.animations.helps ^= true;
        }
    });
    if engine.animations.reads.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Читаю файл…").size(13.0).color(p.text));
        });
    } else if let Some((said, good)) = &engine.animations.said {
        ui.add(egui::Label::new(RichText::new(said).size(13.0).color(if *good { p.success } else { p.danger })).wrap());
    }
    let all = engine.animations.all.clone();
    if all.is_empty() || engine.animations.helps {
        egui::Frame::new().fill(p.layer).corner_radius(6).inner_margin(14.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(kit::semibold("Как сделать свою анимацию", 14.0).color(p.text));
            for line in [
                "1. Возьмите героя под управление и нажмите «Скелет для Blender».",
                "2. В Blender: File, Import, glTF. Двигайте кости и ставьте ключи.",
                "3. File, Export, glTF 2.0 (.glb). Перетащите файл в это окно.",
                "4. Назначьте клавишу и нажмите её на поле.",
            ] {
                ui.label(RichText::new(line).size(13.0).color(p.text_secondary));
            }
        });
    }
    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
        // this hero's own first
        let fits = |one: &&Entry| engine.animations.skeleton.as_ref().is_none_or(|known| one.fits(&known.1));
        let (own, others): (Vec<&Entry>, Vec<&Entry>) = all.iter().partition(fits);
        for one in own.into_iter().chain(others) {
            row(ui, engine, one, &all, unit);
        }
    });
}
fn row(ui: &mut egui::Ui, engine: &mut Engine, one: &Entry, all: &[Entry], unit: Option<u32>) {
    let p = kit::pal(ui);
    let fits = engine.animations.skeleton.as_ref().is_none_or(|known| one.fits(&known.1));
    let plays = engine.animations.playing.iter().any(|(who, name)| Some(*who) == unit && *name == one.name);
    egui::Frame::new().fill(p.layer).stroke(egui::Stroke::new(1.0, if plays { p.accent } else { p.stroke })).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.push_id(&one.name, |ui| ui.horizontal(|ui| {
            let why = if fits { if plays { "Остановить" } else { "Показать на герое" } } else { "Она сделана для другой модели" };
            if kit::icon_button(ui, if plays { icons::STOP } else { icons::PLAY }, plays, unit.is_some() && fits, why, None).clicked() {
                if let Some(unit) = unit.filter(|_| fits) {
                    play(engine, unit, if plays { "" } else { &one.name });
                }
            }
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                if let Some((_, mut name)) = engine.animations.renames.clone().filter(|(old, _)| *old == one.name) {
                    let field = ui.add(egui::TextEdit::singleline(&mut name).desired_width(280.0).char_limit(60));
                    field.request_focus();
                    engine.animations.renames = Some((one.name.clone(), name.clone()));
                    if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        rename(engine, &one.name, &name);
                    } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) || (field.lost_focus() && !field.has_focus()) {
                        engine.animations.renames = None;
                    }
                } else {
                    ui.add(egui::Label::new(kit::semibold(&one.name, 14.0).color(if fits { p.text } else { p.text_tertiary })).truncate());
                }
                let how = if one.again { "по кругу" } else { "один раз" };
                ui.label(RichText::new(format!("{} · {} с · {how}", short(&one.model), format!("{:.1}", one.seconds).replace('.', ","))).size(12.0).color(p.text_secondary));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let more = kit::icon_button(ui, icons::DOTS_THREE_VERTICAL, false, true, "Ещё", None);
                egui::Popup::menu(&more).width(270.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    let (mut again, mut stays) = (one.again, one.stays);
                    if kit::switch_row(ui, icons::REPEAT, "Повторять по кругу", &mut again) | kit::switch_row(ui, icons::PERSON_SIMPLE_WALK, "Продолжать на ходу", &mut stays) {
                        if let Err(why) = change(&one.name, |clip| (clip.again, clip.stays) = (again, stays)) {
                            engine.animations.say(why, false);
                        }
                        engine.animations.looked_at = None;
                    }
                    if kit::menu_item(ui, icons::PENCIL_SIMPLE, "Переименовать", None, true).clicked() {
                        engine.animations.renames = Some((one.name.clone(), one.name.clone()));
                        ui.close();
                    }
                    if kit::menu_item(ui, icons::EXPORT, "Открыть в Blender: файл .glb", None, fits && unit.is_some()).clicked() {
                        engine.animations.to_export = Some(Some(one.name.clone()));
                        ui.close();
                    }
                    let sure = engine.animations.to_delete.as_deref() == Some(&one.name);
                    if kit::menu_item(ui, icons::TRASH, if sure { "Точно удалить?" } else { "Удалить" }, None, true).clicked() {
                        if sure {
                            delete(engine, &one.name);
                            ui.close();
                        } else {
                            engine.animations.to_delete = Some(one.name.clone());
                        }
                    }
                });
                let combo = engine_keys::of_an_animation(&one.name).map(|key| key.0);
                if let Some(new) = engine_keys::key_button(ui, "key", combo.as_deref()) {
                    // the same key may do for animations of other models: each hero has his own then
                    let beside = |name: &str| all.iter().find(|other| other.name == name).is_some_and(|other| other.model != one.model);
                    if let Some(said) = engine_keys::bind_animation(&one.name, new.as_deref(), beside) {
                        engine.animations.say(said, true);
                    }
                }
            });
        }));
    });
}
fn rename(engine: &mut Engine, old: &str, new: &str) {
    engine.animations.renames = None;
    if new.trim() == old || new.trim().is_empty() {
        return;
    }
    let new = good_name(new);
    match std::fs::rename(path_of(old), path_of(&new)) {
        Ok(()) => engine_keys::animation_is(old, Some(&new)),
        Err(why) => engine.animations.say(why.to_string(), false),
    }
    engine.animations.looked_at = None;
}
fn delete(engine: &mut Engine, name: &str) {
    engine.animations.to_delete = None;
    match std::fs::remove_file(path_of(name)) {
        Ok(()) => engine_keys::animation_is(name, None),
        Err(why) => engine.animations.say(why.to_string(), false),
    }
    engine.animations.looked_at = None;
}
/// anim window | import FILE | export [NAME] | key COMBO NAME | play NAME | stop | press COMBO
pub fn automation(engine: &mut Engine, line: &str) -> Result<(), String> {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let unit = engine.tactics.unit.map(|(tag, _)| tag).ok_or("no hero is led");
    match word {
        "window" => engine.animations.open ^= true,
        "handhold" if engine.sandbox && matches!(rest, "on" | "off") => anim::handhold::enable(unit?, rest == "on"),
        "import" => engine.animations.to_read.push(PathBuf::from(rest)),
        "export" => engine.animations.to_export = Some((!rest.is_empty()).then(|| rest.to_owned())),
        "key" => {
            let (combo, name) = rest.split_once(' ').ok_or("COMBO NAME")?;
            let model = |name: &str| Clip::read(&std::fs::read(path_of(name)).ok()?).ok().map(|clip| clip.model);
            let own = model(name);
            engine_keys::bind_animation(name, Some(combo), |other| model(other) != own);
        }
        "play" => play(engine, unit?, rest),
        "stop" => play(engine, unit?, ""),
        // as if the key had been pressed
        "press" => {
            let (unit, names) = (unit?, engine_keys::on_the_key(rest));
            let wish = Wish::new(engine, unit, names);
            engine.animations.wishes.push(wish);
        }
        _ => return Err("anim window|handhold on/off|import|export|key|play|stop|press".to_owned()),
    }
    Ok(())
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
