//! The pencil over the ground: the textures of the map's list, laid on by the mouse. What is drawn is seen at once as a draft with the game's own
//! pictures; the engine gets it when the map is built (relief.rs, «Собрать»).
use super::land::Eye;
use super::tools::Tool;
use super::{Editor, Going};
use crate::egui::{self, epaint::Vertex, Color32, ColorImage, Mesh, Painter, Pos2, Rect, TextureHandle, TextureId, TextureOptions};
use crate::engine_view::Engine;
use egui_phosphor::regular as icons;
use hots_formats::repaint::{self, mixed};
use hots_map_catalog::grounds::{self, Ground};
use hots_map_catalog::waters::{self, Water};
use hots_map_project::{Alike, At, Coat, Dyes, Family, Fixed, Grain, GrainForm, Mix, Paint, Pencil, Shape, Stain, Symmetry, Trace, BLOCK, FAMILIES, MIXES, MOST_STAINS, POINTS, SIDE};
use std::collections::{hash_map::DefaultHasher, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The pictures of the textures are kept so large: one lies on about ten cells.
pub(super) const PICTURE: usize = 256;
/// So many pixels of the draft for a point of the paint.
const FINE: usize = 2;
/// Of a picture on the screen the draft's textures take no more than that.
const BUDGET: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Brush,
    Road,
    Area,
    Soften,
    Wipe,
}
impl Kind {
    pub const ALL: [(Self, &'static str, &'static str, &'static str, &'static str); 5] = [
        (Self::Brush, "brush", "Кисть", icons::PAINT_BRUSH, "Рисуйте текстурой по земле. С Shift стирает"),
        (Self::Road, "road", "Дорога", icons::PATH, "Протяните от одного места до другого: ляжет ровная полоса"),
        (Self::Area, "area", "Залить", icons::SELECTION, "Обведите прямоугольник: он весь станет этой текстурой"),
        (Self::Soften, "soften", "Размыть", icons::DROP, "Края нарисованного мягко расходятся"),
        (Self::Wipe, "wipe", "Стереть", icons::ERASER, "Вернуть краску, какой она была у земли"),
    ];
    fn name(self) -> &'static str {
        Self::ALL.iter().find(|one| one.0 == self).map_or("", |one| one.2)
    }
    /// It lays on the texture that was chosen.
    pub fn lays(self) -> bool {
        matches!(self, Self::Brush | Self::Road | Self::Area)
    }
}
pub(super) struct Hand {
    pub kind: Kind,
    /// By its name in the game's data; none: the first of the map's list.
    pub texture: Option<String>,
    /// Cells.
    pub radius: f64,
    /// Of the radius, 0 to 1.
    pub soft: f64,
    /// 0 to 1: how much of the ground is covered.
    pub force: f64,
    /// Several textures at once, by the mix's key; none: the one texture, lying as `grain` says.
    pub mix: Option<&'static str>,
    pub grain: Grain,
    going: Option<Work>,
}
impl Default for Hand {
    fn default() -> Self {
        Self { kind: Kind::Brush, texture: None, radius: 2.5, soft: 0.5, force: 1.0, mix: None, grain: Grain::default(), going: None }
    }
}
impl Hand {
    pub fn is_down(&self) -> bool {
        self.going.is_some()
    }
}
struct Work {
    trace: Trace,
    from: At,
    last: At,
}

/// A texture of the map's list as the panel shows it.
pub(super) struct Slot {
    /// In the map's list: eight for each set.
    pub place: u8,
    pub set: u8,
    pub name: String,
    pub label: String,
    pub stuff: &'static str,
    /// Neither the ground nor the user's paint shows it anywhere: it can be changed without anything being seen.
    pub is_free: bool,
    /// The user has put it there.
    pub is_own: bool,
}

pub(super) type Pixels = Arc<Vec<[u8; 3]>>;
/// The game's textures, read by a thread of their own: the list first, then the pictures that are asked for.
#[derive(Default)]
pub(super) struct Colors {
    asks: Option<Sender<String>>,
    told: Option<Receiver<Told>>,
    pub grounds: Arc<Vec<Ground>>,
    pub waters: Arc<Vec<Water>>,
    pictures: HashMap<String, Option<(Pixels, TextureHandle)>>,
    asked: HashSet<String>,
    pub trouble: Option<String>,
}
enum Told {
    Waters(Vec<Water>),
    Grounds(Vec<Ground>),
    Picture(String, Option<Vec<[u8; 3]>>),
    Trouble(String),
}
impl Colors {
    fn start(&mut self, context: egui::Context) {
        let ((asks, asked), (tell, told)) = (mpsc::channel::<String>(), mpsc::channel());
        (self.asks, self.told) = (Some(asks), Some(told));
        std::thread::spawn(move || {
            let mut storage = match hots_game_data::discover_installation().map_err(|why| why.to_string()).and_then(|game| hots_map_catalog::open(&game, &crate::casc_cache_root())) {
                Ok(storage) => storage,
                Err(why) => return drop(tell.send(Told::Trouble(why))),
            };
            let _ = tell.send(grounds::read(&mut storage).map_or_else(Told::Trouble, Told::Grounds));
            let _ = tell.send(waters::read(&mut storage).map_or_else(Told::Trouble, Told::Waters));
            context.request_repaint();
            while let Ok(path) = asked.recv() {
                let picture = grounds::picture(&storage, &path, PICTURE).ok();
                if tell.send(Told::Picture(path, picture)).is_err() {
                    break;
                }
                context.request_repaint();
            }
        });
    }
    fn go_on(&mut self, context: &egui::Context) {
        if self.told.is_none() {
            self.start(context.clone());
        }
        while let Some(told) = self.told.as_ref().and_then(|told| told.try_recv().ok()) {
            match told {
                Told::Grounds(all) => self.grounds = Arc::new(all),
                Told::Waters(all) => self.waters = Arc::new(all),
                Told::Trouble(why) => self.trouble = Some(why),
                Told::Picture(path, picture) => {
                    let picture = picture.map(|pixels| {
                        let image = ColorImage::from_rgb([PICTURE, PICTURE], pixels.as_flattened());
                        (Arc::new(pixels), context.load_texture("ground", image, TextureOptions::LINEAR))
                    });
                    self.pictures.insert(path, picture);
                }
            }
        }
    }
    /// None: not yet; it is asked for. Some(None): there is none.
    fn picture(&mut self, path: &str) -> Option<&Option<(Pixels, TextureHandle)>> {
        if !self.pictures.contains_key(path) && self.asked.insert(path.to_owned()) {
            if let Some(asks) = &self.asks {
                let _ = asks.send(path.to_owned());
            }
        }
        self.pictures.get(path)
    }
}
/// The draft of one block.
struct Shown {
    now: Option<Coat>,
    built: Option<Coat>,
    names: u64,
    /// None: nothing in it is seen otherwise than it was built.
    texture: Option<TextureHandle>,
}
#[derive(Default)]
pub(super) struct Painting {
    pub hand: Hand,
    pub colors: Colors,
    ground: Option<(String, Arc<repaint::Paint>)>,
    shown: HashMap<[i32; 2], Shown>,
    /// The pictures of the mixes, by what they are of.
    mixes: HashMap<String, TextureHandle>,
    /// The places that are used by the user's paint, and the step of the history that was looked at.
    used: ((usize, usize), BTreeSet<u8>),
}
fn is_same(a: Option<&Coat>, b: Option<&Coat>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.is_same(b),
        (a, b) => a.is_none() && b.is_none(),
    }
}
/// The family of the game's things whose textures this map has the most of.
pub(super) fn family_of(slots: &[Slot]) -> &'static Family {
    use hots_map_project::Stuff::{Earth, Grass, Mud, Paved, Road, Rock, Shore};
    let has = |family: &Family| [Grass, Earth, Mud, Road, Rock, Shore, Paved].into_iter().filter(|stuff| slots.iter().any(|slot| slot.name.eq_ignore_ascii_case(family.texture(*stuff)))).count();
    FAMILIES.iter().rev().max_by_key(|family| has(family)).unwrap_or(&FAMILIES[0])
}
/// A mix out of this map's textures: their names, how each lies, how strong it is.
fn stains_of(mix: &Mix, slots: &[Slot]) -> Vec<(String, Grain, f64)> {
    let family = family_of(slots);
    mix.stains.iter().take(MOST_STAINS).map(|(stuff, form, size, share, force)| (super::areas::fitted(slots, family, family.texture(*stuff)), Grain::new(*form, *size, *share), *force)).collect()
}
pub(super) fn names_in(ground: &repaint::Paint, paint: &Paint) -> Vec<String> {
    ground.textures.iter().enumerate().map(|(place, name)| paint.textures().get(&(place as u8)).unwrap_or(name).clone()).collect()
}

/// Those of the user's textures that neither the game's data nor the map has an entry for, with their pictures. In the thread that writes the map: it
/// reads the game's list anew, a map may be opened before the editor has it.
pub(super) fn new_entries(paint: &Paint, members: &[hots_formats::mpq_write::Member]) -> Result<Vec<(String, String)>, String> {
    if paint.textures().is_empty() {
        return Ok(Vec::new());
    }
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let all = grounds::read(&mut hots_map_catalog::open(&game, &crate::casc_cache_root())?)?;
    let own = repaint::Paint::read(members)?.own;
    let mut new = Vec::new();
    for name in paint.textures().values().collect::<BTreeSet<_>>() {
        if own.iter().any(|(own, _)| own.eq_ignore_ascii_case(name)) {
            continue;
        }
        if super::own_ground::is_own(name) {
            new.push((name.clone(), hots_formats::own_ground::picture_of(name)));
            continue;
        }
        let ground = all.iter().find(|ground| ground.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("текстуры «{name}» нет в установленной игре"))?;
        if ground.is_bare {
            new.push((name.clone(), ground.picture.clone()));
        }
    }
    Ok(new)
}

impl Editor {
    /// The paint of the ground below, once the map was opened.
    pub(super) fn ground_paint(&mut self) -> Option<Arc<repaint::Paint>> {
        let slug = &self.project.ground;
        if self.painting.ground.as_ref().is_none_or(|(of, _)| of != slug) {
            self.painting.ground = crate::engine_training::paint_of(slug).map(|paint| (slug.clone(), paint));
            self.painting.shown.clear();
            self.painting.used = Default::default();
        }
        self.painting.ground.as_ref().map(|(_, paint)| paint.clone())
    }
    /// The file of a texture's picture: the map's own ones first.
    fn file_of(&self, name: &str) -> Option<String> {
        let own = self.painting.ground.as_ref().and_then(|(_, ground)| ground.own.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)));
        own.map(|(_, file)| file.clone()).or_else(|| self.painting.colors.grounds.iter().find(|ground| ground.name.eq_ignore_ascii_case(name)).map(|ground| ground.picture.clone()))
    }
    /// None: not yet; Some(None): there is none.
    fn ground_picture(&mut self, name: &str) -> Option<Option<(Pixels, TextureHandle)>> {
        if super::own_ground::is_own(name) {
            return self.own_picture(name);
        }
        let file = self.file_of(name)?;
        self.painting.colors.picture(&file).cloned()
    }
    /// For the panel; none: it is still being read, or there is none.
    pub(super) fn picture_of(&mut self, name: &str) -> Option<TextureId> {
        self.ground_picture(name)?.map(|(_, texture)| texture.id())
    }
    /// The textures one can paint with here, set by set. Empty: the ground is not known yet.
    pub(super) fn slots(&mut self) -> Vec<Slot> {
        let Some(ground) = self.ground_paint() else { return Vec::new() };
        let history = self.project.history();
        let step = (history.done() + 1, history.steps().len());
        if self.painting.used.0 != step && !self.painting.hand.is_down() {
            let mut used = BTreeSet::new();
            for (block, coat) in self.lining.cast.paint.coats() {
                let Some(set) = ground.set(block) else { continue };
                let all = coat.points().iter().fold(0, |all, point| all | point);
                used.extend((0..8).filter(|k| all >> (4 * k) & 15 != 0).map(|k| (set * 8 + k) as u8));
            }
            self.painting.used = (step, used);
        }
        let sets: BTreeSet<u8> = ground.sets.iter().copied().collect();
        let names = names_in(&ground, self.project.paint());
        let places = sets.iter().flat_map(|set| (0..8).map(move |k| (set * 8 + k, *set)));
        places.filter_map(|(place, set)| {
            let name = names.get(usize::from(place)).filter(|name| !name.is_empty())?.clone();
            let known = self.painting.colors.grounds.iter().find(|one| one.name.eq_ignore_ascii_case(&name));
            // a map's own texture is known by its file only
            let label = if super::own_ground::is_own(&name) { "Своя картинка".to_owned() } else { known.map_or_else(|| name.rsplit_once('_').map_or(name.clone(), |(front, number)| format!("{} · {number}", front.rsplit('_').next().unwrap_or(front))), |known| known.label.clone()) };
            let is_free = ground.used.get(usize::from(place)).is_none_or(|points| *points == 0) && !self.painting.used.1.contains(&place);
            Some(Slot { place, set, label, stuff: known.map_or(if self.painting.colors.grounds.is_empty() { "" } else { "Текстура самой карты" }, |known| known.stuff), is_free, is_own: self.project.paint().textures().contains_key(&place), name })
        }).collect()
    }
    /// The texture in the hand.
    pub(super) fn texture_in_hand(&mut self) -> Option<String> {
        let ground = self.ground_paint()?;
        let names = names_in(&ground, self.project.paint());
        let is_there = |name: &String| ground.sets.iter().collect::<BTreeSet<_>>().iter().any(|set| names.iter().skip(usize::from(**set) * 8).take(8).any(|one| one == name));
        if self.painting.hand.texture.as_ref().is_none_or(|name| !is_there(name)) {
            self.painting.hand.texture = names.get(usize::from(ground.sets.first().copied().unwrap_or(0)) * 8).cloned();
        }
        self.painting.hand.texture.clone()
    }
    /// Another texture in a place of the list; None: the ground's own again.
    pub(super) fn swap_texture(&mut self, place: u8, name: Option<&str>) {
        let Some(ground) = self.ground_paint() else { return };
        let names = names_in(&ground, self.project.paint());
        let Some(old) = names.get(usize::from(place)).filter(|old| !old.is_empty()).cloned() else { return };
        let set = usize::from(place / 8) * 8;
        let new = name.unwrap_or(&ground.textures[usize::from(place)]).to_owned();
        if names[set..set + 8].iter().enumerate().any(|(k, one)| set + k != usize::from(place) && one.eq_ignore_ascii_case(&new)) {
            return self.say("Эта текстура уже есть в наборе");
        }
        let own = name.filter(|name| !ground.textures[usize::from(place)].eq_ignore_ascii_case(name));
        if self.project.swap(place, own, "Краска: другая текстура") {
            if self.painting.hand.texture.as_ref() == Some(&old) {
                self.painting.hand.texture = Some(new);
            }
            self.look_at_the_draft();
            self.touched();
        }
    }
    /// The texture that is strongest at a place.
    fn texture_at(&mut self, at: At) -> Option<String> {
        let ground = self.ground_paint()?;
        let [x, y] = at.real().map(|k| (k * f64::from(POINTS)).floor() as i32);
        let set = ground.set([x.div_euclid(SIDE), y.div_euclid(SIDE)])?;
        let is = mixed(ground.point(x as usize, y as usize), self.lining.cast.paint.point(x, y));
        let layer = (0..8).max_by_key(|k| is >> (4 * k) & 15)?;
        names_in(&ground, self.project.paint()).get(set * 8 + layer).cloned()
    }

    fn pencil(&mut self, reversed: bool) -> Option<Pencil> {
        let ground = self.ground_paint()?;
        let name = self.texture_in_hand()?;
        let hand = &self.painting.hand;
        let does = match hand.kind {
            Kind::Soften => Dyes::Soften(Alike::of(&names_in(&ground, self.project.paint()))),
            Kind::Wipe => Dyes::Wipe,
            _ if reversed => Dyes::Wipe,
            _ => {
                let names = names_in(&ground, self.project.paint());
                let layers = |name: &str| std::array::from_fn(|set| names.iter().skip(set * 8).take(8).position(|one| one.eq_ignore_ascii_case(name)).map(|layer| layer as u8));
                if let Some(mix) = hand.mix.and_then(Mix::of) {
                    let slots = self.slots();
                    let mut stains = [None; MOST_STAINS];
                    for (stain, (name, grain, force)) in stains.iter_mut().zip(stains_of(mix, &slots)) {
                        *stain = Some(Stain { layers: layers(&name), grain, force: (force * 256.0) as i32 });
                    }
                    Dyes::Mix(stains)
                } else if hand.grain.form != GrainForm::Even {
                    let mut stains = [None; MOST_STAINS];
                    stains[0] = Some(Stain { layers: layers(&name), grain: hand.grain, force: 256 });
                    Dyes::Mix(stains)
                } else {
                    Dyes::Put(layers(&name))
                }
            }
        };
        let hand = &self.painting.hand;
        let of = |share: f64| (share.clamp(0.0, 1.0) * 256.0).round() as i32;
        Some(Pencil { does, radius: Fixed::of(hand.radius).0, soft: of(hand.soft), force: of(hand.force).max(18) })
    }
    /// A mix is in the hand, with the brush it is best drawn with.
    pub(super) fn take_mix(&mut self, mix: &'static Mix) {
        let hand = &mut self.painting.hand;
        (hand.mix, hand.soft) = (Some(mix.key), mix.soft);
        if !hand.kind.lays() {
            hand.kind = Kind::Brush;
        }
    }
    /// What a stroke of a mix looks like on this map; none: its pictures are still being read.
    pub(super) fn picture_of_mix(&mut self, context: &egui::Context, mix: &'static Mix, slots: &[Slot]) -> Option<TextureId> {
        const WIDE: usize = 132;
        const HIGH: usize = 84;
        let stains = stains_of(mix, slots);
        // under it lies what the mix itself has not
        let under = slots.iter().find(|slot| slot.stuff == "Трава" && stains[0].0 != slot.name).or_else(|| slots.iter().find(|slot| stains[0].0 != slot.name))?.name.clone();
        let key = stains.iter().fold(format!("{} {under}", mix.key), |key, one| key + " " + &one.0);
        if let Some(texture) = self.painting.mixes.get(&key) {
            return Some(texture.id());
        }
        let mut pictures = Vec::new();
        for name in std::iter::once(&under).chain(stains.iter().map(|one| &one.0)) {
            pictures.push(self.ground_picture(name)??.0);
        }
        // fourteen cells wide: one picture of a texture lies on ten
        let cell = 14.0 / WIDE as f64;
        let pixels: Vec<Color32> = (0..WIDE * HIGH).map(|k| {
            let at = [(k % WIDE) as f64 * cell, (HIGH - k / WIDE) as f64 * cell];
            let of = |picture: &Pixels| {
                let [i, j] = at.map(|k| (k / 10.0 * PICTURE as f64) as usize % PICTURE);
                picture[(PICTURE - 1 - j) * PICTURE + i].map(f64::from)
            };
            let from_the_way = (at[1] - HIGH as f64 * cell / 2.0 - (at[0] / 2.6).sin() * 0.35).abs();
            let t = ((3.7 - from_the_way) / (3.7 * mix.soft.max(0.05))).clamp(0.0, 1.0);
            let brush = t * t * (3.0 - 2.0 * t);
            let mut color = of(&pictures[0]);
            for (n, (_, grain, force)) in stains.iter().enumerate() {
                let by = grain.strength(at, brush, 0x9a1 + n as u64 * 77) * force;
                let new = of(&pictures[n + 1]);
                (0..3).for_each(|c| color[c] += (new[c] - color[c]) * by);
            }
            let [r, g, b] = color.map(|c| (c * 1.12).clamp(0.0, 255.0) as u8);
            Color32::from_rgb(r, g, b)
        }).collect();
        let texture = context.load_texture("mix", ColorImage { size: [WIDE, HIGH], pixels, source_size: egui::vec2(WIDE as f32, HIGH as f32) }, TextureOptions::LINEAR);
        Some(self.painting.mixes.entry(key).or_insert(texture).id())
    }
    fn draw(&mut self, trace: &mut Trace, pencil: Pencil, shape: Shape) {
        if let Some(ground) = self.ground_paint() {
            self.project.draw(trace, pencil, shape, &|block| ground.set(block));
            self.look_at_the_draft();
        }
    }
    fn drawn(&mut self, trace: Trace, kind: Kind) -> bool {
        let has = self.project.drawn(trace, &format!("Краска: {}", kind.name().to_lowercase()));
        if has {
            self.touched();
        }
        has
    }
    /// The stroke in hand has not been.
    pub(super) fn drop_the_drawing(&mut self) {
        if let Some(work) = self.painting.hand.going.take() {
            self.project.undrawn(work.trace);
            self.look_at_the_draft();
        }
    }

    /// The pointer while the pencil is in the hand.
    pub(super) fn pencil_on(&mut self, ui: &egui::Ui, response: &egui::Response, engine: &Engine, whole: Rect, elsewhere: bool) {
        let eye = Eye::new(&engine.shared.talk.cameras().shown, whole);
        let (pressed, right, down, shift, latest) = ui.input(|input| {
            let pointer = &input.pointer;
            (pointer.primary_pressed(), pointer.secondary_pressed(), pointer.primary_down(), input.modifiers.shift, pointer.latest_pos())
        });
        let hover = response.hover_pos().filter(|at| whole.contains(*at) && !elsewhere);
        let here = if self.painting.hand.is_down() { latest } else { hover };
        self.under.ground = here.and_then(|at| self.meets(&eye, at));
        let at = self.under.at();
        if self.going != Going::Edited || !self.land.is_known() || self.ground_paint().is_none() {
            return self.drop_the_drawing();
        }
        if right && hover.is_some() {
            if self.painting.hand.is_down() { self.drop_the_drawing() } else { self.let_go() }
            return;
        }
        if let (true, Some(_), Some(from)) = (pressed, hover, at) {
            self.painting.hand.going = Some(Work { trace: Trace::new(self.project.paint()), from, last: from });
            self.tell_of_the_line(from);
        }
        if let (Some(mut work), Some(pencil)) = (self.painting.hand.going.take(), self.pencil(shift)) {
            let kind = self.painting.hand.kind;
            let at = at.unwrap_or(work.last);
            let shape = match kind {
                Kind::Road => (!down).then_some(Shape::Way(work.from, at)),
                Kind::Area => (!down).then_some(Shape::Area(work.from, at)),
                _ => Some(Shape::Way(work.last, at)),
            };
            if let Some(shape) = shape {
                self.draw(&mut work.trace, pencil, shape);
            }
            work.last = at;
            if down {
                self.painting.hand.going = Some(work);
            } else {
                let (from, to) = (work.from, at);
                if !self.drawn(work.trace, kind) && matches!(pencil.does, Dyes::Put(_)) {
                    self.why_nothing(pencil, [from, to]);
                }
            }
            ui.ctx().request_repaint();
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }
    fn why_nothing(&mut self, pencil: Pencil, places: [At; 2]) {
        let Some(ground) = self.ground_paint() else { return };
        let Dyes::Put(layers) = pencil.does else { return };
        let block = |at: At| at.real().map(|k| (k / f64::from(BLOCK)).floor() as i32);
        if places.iter().filter_map(|at| ground.set(block(*at))).any(|set| layers.get(set).copied().flatten().is_none()) {
            self.say("У этой части карты свой набор текстур: выберите другую в списке");
        }
    }
    /// The keys of the pencil. False: it is not one of them.
    pub(super) fn pencil_key(&mut self, key: egui::Key, shift: bool) -> bool {
        use egui::Key;
        const NUMBERS: [Key; 8] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
        let up = match key {
            Key::OpenBracket => -1.0,
            Key::CloseBracket => 1.0,
            Key::I => {
                if let Some(name) = self.under.at().and_then(|at| self.texture_at(at)) {
                    self.painting.hand.texture = Some(name);
                }
                return true;
            }
            _ => {
                let Some(k) = NUMBERS.iter().position(|one| *one == key) else { return false };
                // of the set the hand paints with
                let (now, slots) = (self.texture_in_hand(), self.slots());
                let set = slots.iter().find(|slot| Some(&slot.name) == now.as_ref()).map(|slot| slot.set);
                if let Some(slot) = slots.iter().find(|slot| Some(slot.set) == set && usize::from(slot.place % 8) == k) {
                    self.painting.hand.texture = Some(slot.name.clone());
                }
                return true;
            }
        };
        let hand = &mut self.painting.hand;
        if shift { hand.force = (hand.force + up * 0.1).clamp(0.1, 1.0) } else { hand.radius = (hand.radius + up * if hand.radius + up * 0.5 < 5.0 { 0.5 } else { 1.0 }).clamp(0.5, 20.0) }
        true
    }

    // ---- on the picture

    /// The pictures of the blocks whose paint is another one than the engine's. What takes too long comes with the next picture.
    pub(super) fn go_on_with_the_paint(&mut self, context: &egui::Context) {
        if !self.on {
            return;
        }
        // the list takes a second or two: it is to be there when the pencil comes into the hand
        self.painting.colors.go_on(context);
        self.go_on_with_own_grounds(context);
        self.go_on_with_the_lines();
        if !matches!(self.tool, Tool::Paint | Tool::Line) && !self.is_off {
            return;
        }
        let Some(ground) = self.ground_paint() else { return };
        let (now, built) = (self.lining.cast.paint.clone(), self.seen_cast().paint.clone());
        let (names, names_built) = (names_in(&ground, &now), names_in(&ground, &built));
        let mut blocks: BTreeSet<[i32; 2]> = now.differs(&built).into_iter().collect();
        if names != names_built {
            let changed = |set: u8| (0..8).any(|k| names.get(usize::from(set) * 8 + k) != names_built.get(usize::from(set) * 8 + k));
            blocks.extend(ground.sets.iter().enumerate().filter(|(_, set)| changed(**set)).map(|(k, _)| [(k % ground.wide) as i32, (k / ground.wide) as i32]));
        }
        self.painting.shown.retain(|block, _| blocks.contains(block));
        let mut hasher = DefaultHasher::new();
        (&names, &names_built).hash(&mut hasher);
        let stamp = hasher.finish();
        let begun = Instant::now();
        for block in blocks {
            let (coat, coat_built) = (now.coat(block), built.coat(block));
            if self.painting.shown.get(&block).is_some_and(|shown| shown.names == stamp && is_same(shown.now.as_ref(), coat) && is_same(shown.built.as_ref(), coat_built)) {
                continue;
            }
            if begun.elapsed() > BUDGET {
                context.request_repaint();
                break;
            }
            let Some(set) = ground.set(block) else { continue };
            let set = set * 8..set * 8 + 8;
            let (own, own_built) = (&names[set.clone()], &names_built[set]);
            let Some(image) = self.picture_of_block(&ground, block, [coat, coat_built], [own, own_built]) else { continue };
            let texture = image.map(|image| match self.painting.shown.remove(&block).and_then(|shown| shown.texture) {
                Some(mut texture) => {
                    texture.set(image, TextureOptions::LINEAR);
                    texture
                }
                None => context.load_texture("paint", image, TextureOptions::LINEAR),
            });
            self.painting.shown.insert(block, Shown { now: coat.cloned(), built: coat_built.cloned(), names: stamp, texture });
        }
    }
    /// What has come to be more than it was, over the picture of what is there. None: a texture is still being read; Some(None): nothing has.
    fn picture_of_block(&mut self, ground: &repaint::Paint, block: [i32; 2], coats: [Option<&Coat>; 2], names: [&[String]; 2]) -> Option<Option<ColorImage>> {
        let points = SIDE as usize;
        let from = block.map(|k| k as usize * points);
        let mut gains = vec![[0u8; 8]; points * points];
        let mut needed = 0u8;
        let mut sums = vec![15u8; points * points];
        for (k, gain) in gains.iter_mut().enumerate() {
            let below = ground.point(from[0] + k % points, from[1] + k / points);
            let [is, was] = coats.map(|coat| mixed(below, coat.map_or(0, |coat| coat.points()[k])));
            for layer in 0..8 {
                let part = |point: u32| (point >> (4 * layer) & 15) as u8;
                let more = if names[0][layer] == names[1][layer] { part(is).saturating_sub(part(was)) } else { part(is) };
                gain[layer] = more;
                needed |= u8::from(more != 0) << layer;
            }
            sums[k] = (0..8).map(|layer| (is >> (4 * layer) & 15) as u8).sum::<u8>().max(1);
        }
        if needed == 0 {
            return Some(None);
        }
        let mut pictures: [Option<Pixels>; 8] = Default::default();
        for layer in (0..8).filter(|layer| needed >> layer & 1 == 1) {
            pictures[layer] = self.ground_picture(&names[0][layer])?.map(|(pixels, _)| pixels);
        }
        // where a pixel lies in a texture that is laid so many times over the map
        let wide = points * FINE;
        let by = self.project.pattern.map_or(1.0, |by| by.real() as f32);
        let step = [0, 1].map(|k| ground.tiles[k] / by / ([ground.wide, ground.high][k] * wide) as f32 * PICTURE as f32);
        let texel = |k: usize, at: usize| (((from[k] * FINE + at) as f32 + 0.5) * step[k]) as usize % PICTURE;
        let across: Vec<usize> = (0..wide).map(|x| texel(0, x)).collect();
        let mut pixels = Vec::with_capacity(wide * wide);
        for y in 0..wide {
            let row = texel(1, y) * PICTURE;
            for x in 0..wide {
                let k = y / FINE * points + x / FINE;
                let (mut color, mut sum) = ([0u32; 3], 0u32);
                for layer in 0..8 {
                    if let (more @ 1.., Some(picture)) = (u32::from(gains[k][layer]), &pictures[layer]) {
                        let pixel = picture[row + across[x]];
                        (0..3).for_each(|c| color[c] += u32::from(pixel[c]) * more);
                        sum += more;
                    }
                }
                pixels.push(if sum == 0 { Color32::TRANSPARENT } else {
                    let [r, g, b] = color.map(|c| (c / sum) as u8);
                    Color32::from_rgba_unmultiplied(r, g, b, (sum * 255 / u32::from(sums[k])).min(255) as u8)
                });
            }
        }
        Some(Some(ColorImage::new([wide, wide], pixels)))
    }
    /// The draft on the ground. `is_free`: the minimap is not there.
    pub(super) fn paint_the_drawing(&self, painter: &Painter, eye: &Eye, is_free: &dyn Fn(Pos2) -> bool) {
        let middle = |[x, y]: [i32; 2]| [((x * BLOCK) + BLOCK / 2) as f32, ((y * BLOCK) + BLOCK / 2) as f32, 8.0];
        let mut all: Vec<_> = self.painting.shown.iter().filter_map(|(block, shown)| Some((*block, shown.texture.as_ref()?))).collect();
        all.sort_by(|a, b| eye.far(middle(b.0)).total_cmp(&eye.far(middle(a.0))));
        let near = painter.clip_rect().expand(40.0);
        for (block, texture) in all {
            let [left, bottom] = block.map(|k| k * BLOCK);
            let height = |x: i32, y: i32| self.draft_corner(left + x, bottom + y);
            let corners: Vec<Option<Pos2>> = (0..=BLOCK).flat_map(|y| (0..=BLOCK).map(move |x| [x, y])).map(|[x, y]| eye.at([(left + x) as f32, (bottom + y) as f32, height(x, y)? + 0.02])).collect();
            let at = |x: i32, y: i32| corners[(y * (BLOCK + 1) + x) as usize];
            let mut mesh = Mesh::with_texture(texture.id());
            for y in 0..BLOCK {
                for x in 0..BLOCK {
                    let places = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]];
                    let [Some(a), Some(b), Some(c), Some(d)] = places.map(|[x, y]| at(x, y)) else { continue };
                    if ![a, b, c, d].iter().all(|at| is_free(*at)) || !near.intersects(Rect::from_points(&[a, b, c, d])) {
                        continue;
                    }
                    // a hill that is not built yet has no shadows of the engine's: they are drawn on the paint
                    let is_new = places.iter().any(|[x, y]| self.lining.cast.height(left + x, bottom + y) != self.seen_cast().height(left + x, bottom + y));
                    let light = if is_new { super::relief::light_on(places.map(|[x, y]| height(x, y).unwrap_or(0.0))) / super::relief::light_on([0.0; 4]) } else { 1.0 };
                    let color = Color32::from_gray((light.min(1.0) * 255.0) as u8);
                    let first = mesh.vertices.len() as u32;
                    for (pos, [x, y]) in [a, b, c, d].into_iter().zip(places) {
                        mesh.vertices.push(Vertex { pos, uv: egui::pos2(x as f32 / BLOCK as f32, y as f32 / BLOCK as f32), color });
                    }
                    mesh.add_triangle(first, first + 1, first + 2);
                    mesh.add_triangle(first, first + 2, first + 3);
                }
            }
            painter.add(mesh);
        }
    }
    /// The rings of the pencil and the lines of what is being drawn.
    pub(super) fn pencil_marks(&self) -> (Vec<(At, f64, bool)>, Vec<([f32; 2], [f32; 2])>) {
        let Some(at) = self.under.at() else { return Default::default() };
        let hand = &self.painting.hand;
        let from = hand.going.as_ref().filter(|_| matches!(hand.kind, Kind::Road | Kind::Area)).map(|work| work.from);
        let sides = |at: At| {
            let other = Some(self.project.symmetry.place(at, self.project.middle)).filter(|other| self.project.symmetry != Symmetry::None && *other != at);
            std::iter::once((at, true)).chain(other.map(|other| (other, false)))
        };
        let real = |at: At| at.real().map(|k| k as f32);
        let mut lines = Vec::new();
        if let Some(from) = from {
            for ((a, _), (b, _)) in sides(from).zip(sides(at)) {
                let ([ax, ay], [bx, by]) = (real(a), real(b));
                if hand.kind == Kind::Area {
                    lines.extend([([ax, ay], [bx, ay]), ([bx, ay], [bx, by]), ([bx, by], [ax, by]), ([ax, by], [ax, ay])]);
                } else {
                    let long = (bx - ax).hypot(by - ay).max(0.001);
                    let (i, j) = ((ay - by) / long * hand.radius as f32, (bx - ax) / long * hand.radius as f32);
                    lines.extend([([ax + i, ay + j], [bx + i, by + j]), ([ax - i, ay - j], [bx - i, by - j])]);
                }
            }
        }
        let mut rings = Vec::new();
        if hand.kind != Kind::Area {
            for (at, own) in sides(at).chain(from.into_iter().flat_map(sides)) {
                rings.push((at, hand.radius, own));
                if own && hand.soft > 0.05 && hand.radius * (1.0 - hand.soft) > 0.2 {
                    rings.push((at, hand.radius * (1.0 - hand.soft), false));
                }
            }
        }
        (rings, lines)
    }
    pub(super) fn pencil_hint(&self) -> String {
        let more = Kind::ALL.iter().find(|one| one.0 == self.painting.hand.kind).map_or("", |one| one.4);
        format!("{more}   [ ] — размер   1–8 — текстура   I — взять с земли")
    }

    // ---- the automation

    /// `engine editor paint list | hand KIND | take NUMBER | swap PLACE NAME|- | brush X Y RADIUS [FORCE] | road X Y X Y RADIUS | area X Y X Y | soften, wipe X Y RADIUS`
    /// The pictures of the map's textures, so many times as large as the game has them.
    pub(super) fn set_the_pattern(&mut self, by: f64) {
        let by = hots_map_project::Fixed::of(by.clamp(0.25, 4.0));
        self.project.pattern = Some(by).filter(|by| (by.real() - 1.0).abs() > 0.004);
        self.look_at_the_draft();
        self.touched();
    }
    pub(super) fn paint_told(&mut self, rest: &str) -> Result<(), String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let slots = self.slots();
        if slots.is_empty() || !self.land.is_known() {
            return Err("the ground is not known yet".into());
        }
        let named = |word: &str| Kind::ALL.iter().find(|one| one.1 == word).map(|one| one.0);
        match words[..] {
            ["list"] => {
                for slot in &slots {
                    println!("PAINT {} {} «{}» {}{}{}", slot.place, slot.name, slot.label, slot.stuff, if slot.is_free { " free" } else { "" }, if slot.is_own { " own" } else { "" });
                }
                println!("PAINT all {} {:?}", self.painting.colors.grounds.len(), self.painting.colors.trouble);
            }
            ["own", place, ..] => self.put_a_ground(place.parse().map_err(|_| "a number?")?, std::path::Path::new(rest.splitn(3, ' ').nth(2).ok_or("a file?")?))?,
            ["pattern", by] => self.set_the_pattern(by.parse().map_err(|_| "a number?")?),
            ["hand", kind] => {
                self.let_go();
                (self.tool, self.painting.hand.kind) = (Tool::Paint, named(kind).ok_or("which?")?);
            }
            ["take", place] => self.painting.hand.texture = Some(slots.iter().find(|slot| slot.place.to_string() == place).ok_or("which?")?.name.clone()),
            ["mix", "-"] => self.painting.hand.mix = None,
            ["mix", key] => self.take_mix(Mix::of(key).ok_or_else(|| MIXES.map(|mix| mix.key).join(", "))?),
            ["grain", form, size, share] => {
                let of = |word: &str| word.parse::<f64>().map_err(|_| "a number");
                (self.painting.hand.mix, self.painting.hand.grain) = (None, Grain::new(GrainForm::of(form).ok_or("which?")?, of(size)?, of(share)?));
            }
            ["swap", place, name] => self.swap_texture(place.parse().map_err(|_| "a place")?, Some(name).filter(|name| *name != "-")),
            [kind, ..] => {
                let kind = named(kind).ok_or("list, hand, take, swap, brush, road, area, soften, wipe")?;
                let numbers: Vec<f64> = words[1..].iter().filter_map(|word| word.parse().ok()).collect();
                let of = |k: usize| numbers.get(k).copied();
                let place = |k: usize| of(k).zip(of(k + 1)).map(|(x, y)| At::of(x, y)).ok_or("x y");
                let from = place(0)?;
                let (to, more) = if matches!(kind, Kind::Road | Kind::Area) { (place(2)?, 4) } else { (from, 2) };
                self.painting.hand.kind = kind;
                self.painting.hand.radius = of(more).unwrap_or(self.painting.hand.radius);
                self.painting.hand.force = of(more + 1).unwrap_or(1.0);
                let pencil = self.pencil(false).ok_or("no texture")?;
                let mut trace = Trace::new(self.project.paint());
                self.draw(&mut trace, pencil, if kind == Kind::Area { Shape::Area(from, to) } else { Shape::Way(from, to) });
                if !self.drawn(trace, kind) {
                    self.why_nothing(pencil, [from, to]);
                    return Err("nothing was painted".into());
                }
            }
            [] => return Err("paint what?".into()),
        }
        Ok(())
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
