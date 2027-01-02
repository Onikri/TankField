//! The installed index is shared across matches. Only the engine book knows
//! the current map's unit names and directional variants.
use super::{
    book::{Book, Sort},
    pictures::Pictures,
};
use crate::egui;
use hots_map_catalog::{Catalog, Entry, Kind, Variant};
use hots_map_project::role::MECHANICS;
use hots_map_project::{CampKind, MOST_CAMPS};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{
    mpsc::{self, Receiver},
    Arc,
};

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    pub favorites: HashSet<String>,
    pub recent: Vec<String>,
    #[serde(default)]
    pub variants: HashMap<String, usize>,
}

/// A small sign for a decoration that has no solid model to show.
#[derive(Clone, Copy)]
pub(super) enum Effect {
    Fog,
    Smoke,
    Rain,
    Snow,
    Sun,
    Fireflies,
    Leaves,
    Dust,
    Storm,
    Cloud,
    Rapid,
    Light(egui::Color32, bool),
    Sparks,
}

impl Effect {
    pub fn of(entry: &Entry) -> Option<Self> {
        if entry.section != hots_map_catalog::EFFECTS {
            return None;
        }
        let name = entry.name.to_ascii_lowercase();
        let kind = name
            .strip_prefix("storm_effect_")
            .or_else(|| name.strip_prefix("storm_doodad_"))
            .unwrap_or(&name);
        if kind.contains("lightomni") {
            let color = [
                ("cyan", [85, 227, 245]),
                ("yellow", [255, 215, 72]),
                ("green", [99, 222, 129]),
                ("red", [255, 85, 91]),
                ("orange", [255, 147, 63]),
                ("blue", [85, 144, 255]),
                ("purple", [190, 129, 255]),
                ("white", [255, 255, 255]),
            ]
            .into_iter()
            .find(|(word, _)| kind.contains(word))
            .map_or([255; 3], |(_, color)| color);
            return Some(Self::Light(
                egui::Color32::from_rgb(color[0], color[1], color[2]),
                kind.contains("large"),
            ));
        }
        [
            ("fog", Self::Fog),
            ("smoke", Self::Smoke),
            ("rain", Self::Rain),
            ("snow", Self::Snow),
            ("sunray", Self::Sun),
            ("firefl", Self::Fireflies),
            ("leaves", Self::Leaves),
            ("ash", Self::Dust),
            ("dust", Self::Dust),
            ("storm", Self::Storm),
            ("cloud", Self::Cloud),
            ("rapid", Self::Rapid),
        ]
        .into_iter()
        .find(|(word, _)| kind.contains(word))
        .map(|(_, sign)| sign)
        .or(Some(Self::Sparks))
    }

    pub fn label(entry: &Entry, fallback: &str) -> String {
        if entry.section == hots_map_catalog::EFFECTS {
            let name = entry.name.to_ascii_lowercase();
            if name.contains("groundfog") {
                return "Туман у земли".to_owned();
            }
            if name.contains("sandstorm") {
                return "Песчаная буря".to_owned();
            }
            if name.contains("cloudshadows") {
                return "Тени облаков".to_owned();
            }
            if name.contains("chimneysmoke") {
                return "Дым из трубы".to_owned();
            }
        }
        super::palette::caption(fallback)
    }
}

pub struct Card {
    pub id: String,
    pub label: String,
    pub group: Sort,
    pub section: String,
    pub theme: String,
    pub search: String,
    pub pieces: Vec<(usize, usize)>,
    pub camp: Option<CampKind>,
    /// A unit of a mechanic without a model of its own in the catalogue.
    pub unit: Option<&'static str>,
}

pub struct Library {
    pub catalog: Catalog,
    pub cards: Vec<Card>,
    pub names: HashMap<String, usize>,
    pub sections: BTreeMap<Sort, Vec<String>>,
    pub themes: Vec<String>,
    pub saved: Saved,
    pub file: PathBuf,
}

impl Library {
    fn read(book: Arc<Book>) -> Result<Self, String> {
        let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
        let root = crate::portable_state_root();
        let catalog = hots_map_catalog::load(&game, &root, &crate::casc_cache_root())?;
        let file = root.join("cache/map-catalog/favorites.json");
        let saved = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut cards = Vec::<Card>::new();
        let mut groups = HashMap::<String, usize>::new();
        let mut names = HashMap::new();
        let mut sections = BTreeMap::<Sort, Vec<String>>::new();
        let mut themes = Vec::new();
        let available: HashMap<_, _> = book.entries.iter().map(|e| (e.name.as_str(), e)).collect();
        for (i, entry) in catalog.entries.iter().enumerate() {
            // The first defender can supply a camp model even if the current
            // match does not offer that unit as a separate placement.
            names.insert(entry.name.clone(), i);
            let is_mechanic = MECHANICS.iter().any(|one| one.0 == entry.name);
            if entry.kind != Kind::Decor && !is_mechanic && !available.contains_key(entry.name.as_str()) {
                continue;
            }
            let group = match entry.kind {
                _ if is_mechanic => Sort::Mechanics,
                Kind::Decor if entry.hides => Sort::Bushes,
                Kind::Decor => Sort::Decor,
                Kind::Hero => Sort::Heroes,
                Kind::Unit if entry.unseen => Sort::Buildings,
                Kind::Unit => Sort::Others,
                _ => available[entry.name.as_str()].sort,
            };
            let id = entry
                .set
                .as_ref()
                .filter(|_| group == Sort::Decor)
                .map_or_else(|| entry.name.clone(), |set| format!("set/{set}"));
            let label = if entry.kind == Kind::Decor || !book.is_named(&entry.name) {
                entry.label.clone()
            } else {
                book.label(&entry.name).to_owned()
            };
            let list = sections.entry(group).or_default();
            if !list.contains(&entry.section) {
                list.push(entry.section.clone());
            }
            if !themes.contains(&entry.theme) {
                themes.push(entry.theme.clone());
            }
            let index = *groups.entry(id.clone()).or_insert_with(|| {
                let index = cards.len();
                cards.push(Card {
                    id,
                    label: label.clone(),
                    group,
                    section: entry.section.clone(),
                    theme: entry.theme.clone(),
                    search: String::new(),
                    pieces: Vec::new(),
                    camp: None,
                    unit: None,
                });
                index
            });
            let card = &mut cards[index];
            if label.len() < card.label.len() {
                card.label = label;
            }
            card.search.push(' ');
            card.search.push_str(&entry.search);
            card.pieces
                .extend((0..entry.variants.len()).map(|n| (i, n)));
        }
        let mut labels = HashMap::new();
        for card in &cards {
            *labels.entry(card.label.clone()).or_insert(0) += 1;
        }
        for card in &mut cards {
            if labels[&card.label] > 1 {
                let entry = &catalog.entries[card.pieces[0].0];
                let suffix = if card.theme == "Общие" {
                    entry.name.as_str()
                } else {
                    card.theme.as_str()
                };
                card.label = format!("{} · {suffix}", card.label);
            }
            card.search.push_str(&hots_map_catalog::search(&card.label));
        }
        let mut unique = HashSet::new();
        for card in &mut cards {
            if !unique.insert(card.label.clone()) {
                card.label.push_str(" · ");
                card.label.push_str(&catalog.entries[card.pieces[0].0].name);
            }
        }
        cards.sort_by_key(|card| {
            let item = &catalog.entries[card.pieces[0].0];
            let common = available
                .get(item.name.as_str())
                .is_some_and(|e| e.is_common);
            (card.group, !common, card.label.to_lowercase())
        });
        for kind in CampKind::ALL {
            let mut search = format!("Лагеря {} {}", kind.label(), kind.name());
            for &guard in kind.guards() {
                search.push(' ');
                search.push_str(guard);
                if let Some(&i) = names.get(guard) {
                    search.push(' ');
                    search.push_str(&catalog.entries[i].label);
                }
            }
            cards.push(Card {
                id: format!("camp/{}", kind.name()),
                label: kind.label().to_owned(),
                group: Sort::Camps,
                section: String::new(),
                theme: String::new(),
                search: hots_map_catalog::search(&search),
                pieces: Vec::new(),
                camp: Some(kind),
                unit: None,
            });
        }
        for (name, label, about) in MECHANICS {
            if let Some(card) = cards.iter_mut().find(|card| card.group == Sort::Mechanics && card.id == name) {
                card.label = label.to_owned();
                card.search.push_str(&hots_map_catalog::search(&format!("Механики {label} {about}")));
                continue;
            }
            cards.push(Card {
                id: name.to_owned(),
                label: label.to_owned(),
                group: Sort::Mechanics,
                section: String::new(),
                theme: String::new(),
                search: hots_map_catalog::search(&format!("Механики {label} {about} {name}")),
                pieces: Vec::new(),
                camp: None,
                unit: Some(name),
            });
        }
        // as the list has them: points, machines, belts
        let place = |card: &Card| MECHANICS.iter().position(|one| one.0 == card.id);
        let mut mechanics: Vec<Card> = Vec::new();
        cards.retain_mut(|card| card.group != Sort::Mechanics || {
            mechanics.push(Card { id: std::mem::take(&mut card.id), label: std::mem::take(&mut card.label), group: card.group, section: String::new(), theme: String::new(), search: std::mem::take(&mut card.search), pieces: std::mem::take(&mut card.pieces), camp: None, unit: card.unit });
            false
        });
        mechanics.sort_by_key(place);
        cards.extend(mechanics);
        themes.sort();
        for sections in sections.values_mut() {
            sections.sort();
        }
        Ok(Self {
            catalog,
            cards,
            names,
            sections,
            themes,
            saved,
            file,
        })
    }

    pub fn preview(&self, card: &Card, variant: usize) -> Option<(&Entry, &Variant)> {
        if let Some(kind) = card.camp {
            let guard = self.entry(kind.guards()[0])?;
            return Some((guard, guard.variants.first()?));
        }
        let &(item, model) = card.pieces.get(variant)?;
        let entry = self.catalog.entries.get(item)?;
        Some((entry, entry.variants.get(model)?))
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.names
            .get(name)
            .and_then(|&i| self.catalog.entries.get(i))
    }
}

#[derive(Default)]
pub struct Browser {
    pub loading: Option<Receiver<Result<Library, String>>>,
    writing: Option<mpsc::Sender<Saved>>,
    pub library: Option<Arc<Library>>,
    pub error: Option<String>,
    pub pictures: Option<Pictures>,
    pub open: bool,
    pub layout: usize,
    pub theme: String,
    pub section: String,
    pub tab: usize,
    pub selection: Option<usize>,
    pub variant: usize,
    pub dragging: bool,
    pub drop: Option<(u64, bool, bool)>,
    pub saved: Saved,
    pub results: Vec<usize>,
    pub filter: Option<(String, Sort, String, String, usize, [bool; 2])>,
    /// The ground has the decorations of the game's other battlegrounds in its data: one of the map's own.
    pub lends: bool,
    pub spin: f32,
    pub spin_at: f64,

    pub zoom: f32,
    pub hover: Option<(usize, f64)>,
    pub shown: String,
}

impl Browser {
    pub fn prepare(&mut self, book: &Arc<Book>, context: &egui::Context) {
        if self.library.is_some() || self.error.is_some() {
            return;
        }
        if let Some(loading) = &self.loading {
            match loading.try_recv() {
                Ok(Ok(mut library)) => {
                    self.saved = std::mem::take(&mut library.saved);
                    self.saved.recent.truncate(24);
                    let (send, recv) = mpsc::channel::<Saved>();
                    self.writing = Some(send);
                    let file = library.file.clone();
                    std::thread::spawn(move || {
                        let temp = file.with_extension(format!("{}.tmp", std::process::id()));
                        while let Ok(saved) = recv.recv() {
                            if let Ok(bytes) = serde_json::to_vec(&saved) {
                                if std::fs::write(&temp, bytes).is_ok() {
                                    let _ = std::fs::rename(&temp, &file);
                                }
                            }
                        }
                    });
                    self.pictures = Some(Pictures::start(&library.catalog, context.clone()));
                    self.library = Some(Arc::new(library));
                }
                Ok(Err(why)) => self.error = Some(why),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("Загрузка прервалась".to_owned())
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        } else {
            let book = book.clone();
            let (send, recv) = mpsc::channel();
            self.loading = Some(recv);
            std::thread::spawn(move || {
                let _ = send.send(Library::read(book));
            });
        }
    }

    pub fn save(&self) {
        if let Some(writer) = &self.writing {
            let _ = writer.send(self.saved.clone());
        }
    }

    pub fn select(&mut self, index: usize, variant: usize) {
        if self.selection != Some(index) || self.variant != variant {
            self.spin = 0.;
            self.spin_at = 0.;
            self.zoom = 1.;
        }
        self.selection = Some(index);
        self.variant = variant;
    }

    pub fn filter(&mut self, library: &Library, sort: Sort, search: &str, all: bool) {
        let key = (
            search.to_owned(),
            sort,
            self.theme.clone(),
            self.section.clone(),
            self.tab,
            [all, self.lends],
        );
        if self.filter.as_ref() == Some(&key) {
            return;
        }
        self.filter = Some(key);
        let needle = hots_map_catalog::search(search.trim());
        let words: Vec<_> = needle.split_whitespace().collect();
        let mut results = Vec::new();
        for (i, card) in library.cards.iter().enumerate() {
            if !all && !library.is_public(card) || !self.lends && card.pieces.first().is_some_and(|piece| library.catalog.entries[piece.0].lent) {
                continue;
            }
            // what only a ground of the map's own brings
            if !self.lends && (card.camp.is_some_and(CampKind::needs_own_ground) || card.unit.is_some_and(hots_map_project::role::needs_own_ground)) {
                continue;
            }
            if words.is_empty() {
                if self.tab == 1 && !self.saved.recent.contains(&card.id) {
                    continue;
                }
                if self.tab == 2 && !self.saved.favorites.contains(&card.id) {
                    continue;
                }
                if self.tab == 0 && card.group != sort {
                    continue;
                }
                if card.camp.is_none() && card.group != Sort::Mechanics && !self.theme.is_empty() && card.theme != self.theme {
                    continue;
                }
                if self.tab == 0 && !self.section.is_empty() && card.section != self.section {
                    continue;
                }
                results.push((i, 0));
            } else if let Some(rank) = search_rank(card, &words) {
                results.push((i, rank));
            }
        }
        if !words.is_empty() {
            // A spelling correction should never drown out a real word or its inflections.
            if words.len() == 1 && results.iter().any(|&(_, rank)| rank < 5) {
                results.retain(|&(_, rank)| rank < 5);
            }
            results.sort_by_key(|&(i, rank)| (library.cards[i].group, rank));
        } else if self.tab == 1 {
            results.sort_by_key(|&(i, _)| {
                self.saved
                    .recent
                    .iter()
                    .position(|name| name == &library.cards[i].id)
            });
        }
        self.results = results.into_iter().map(|(i, _)| i).collect();
        if self.selection.is_none_or(|i| !self.results.contains(&i)) {
            self.selection = None;
            if let Some(&first) = self.results.first() {
                self.select(first, self.saved_variant(&library.cards[first]));
            }
        }
    }

    pub fn saved_variant(&self, card: &Card) -> usize {
        self.saved
            .variants
            .get(&card.id)
            .copied()
            .filter(|&n| n < card.pieces.len())
            .unwrap_or_default()
    }

    pub fn remember(&mut self, card: &Card, variant: usize) {
        self.saved.recent.retain(|id| id != &card.id);
        self.saved.recent.insert(0, card.id.clone());
        self.saved.recent.truncate(24);
        self.saved.variants.insert(card.id.clone(), variant);
        self.saved
            .variants
            .retain(|id, _| self.saved.recent.contains(id));
        self.filter = None;
        self.save();
    }
}

impl Library {
    pub fn is_public(&self, card: &Card) -> bool {
        card.group != Sort::Others
            && !super::palette::service_card(self, card)
            && (card.pieces.is_empty()
                || card
                    .pieces
                    .iter()
                    .any(|&(i, _)| !self.catalog.entries[i].helper))
    }

    pub fn card_for(&self, thing: &hots_map_project::Thing) -> Option<(usize, usize)> {
        use hots_map_project::What;
        if let What::Camp(camp) = &thing.what {
            return self
                .cards
                .iter()
                .position(|card| card.camp == Some(camp.kind))
                .map(|i| (i, 0));
        }
        if let Some(i) = self.cards.iter().position(|card| card.unit == Some(thing.what.name())) {
            return Some((i, 0));
        }
        let item = *self.names.get(thing.what.name())?;
        let number = match &thing.what {
            What::Decor(decor) => decor.variation,
            _ => 0,
        };
        self.cards.iter().enumerate().find_map(|(i, card)| {
            card.pieces
                .iter()
                .position(|&(entry, variant)| {
                    entry == item && self.catalog.entries[entry].variants[variant].number == number
                })
                .map(|n| (i, n))
        })
    }
}

/// A single insertion, deletion or substitution, measured in letters.
fn close_word(a: &str, b: &str) -> bool {
    let mut a = a.chars();
    let mut b = b.chars();
    let mut x = a.next();
    let mut y = b.next();
    while x == y && x.is_some() {
        x = a.next();
        y = b.next();
    }
    if x == y {
        return true;
    }
    let a = x.into_iter().chain(a);
    let b = y.into_iter().chain(b);
    a.clone().skip(1).eq(b.clone()) || b.clone().skip(1).eq(a.clone()) || a.skip(1).eq(b.skip(1))
}

fn stem(word: &str) -> &str {
    for suffix in [
        "ами", "ями", "ого", "ему", "ому", "ой", "ая", "ые", "ий", "ый", "ов", "ев", "ам", "ях",
        "ах", "ом", "а", "ы", "и", "у", "я", "е", "о",
    ] {
        if let Some(root) = word.strip_suffix(suffix) {
            if root.chars().count() >= 4 {
                return root;
            }
        }
    }
    word
}

fn search_rank(card: &Card, words: &[&str]) -> Option<usize> {
    let label = hots_map_catalog::search(&card.label);
    let mut rank = 0;
    for &word in words {
        let score = if label == word {
            0
        } else if label.split_whitespace().any(|w| w == word) {
            1
        } else if label.contains(word) {
            2
        } else if card.search.contains(word) {
            3
        } else if word.chars().count() >= 4 {
            let root = stem(word);
            let mut best = None;
            for token in card
                .search
                .split(|c: char| !c.is_alphanumeric())
                .filter(|s| !s.is_empty())
            {
                let other = stem(token);
                if root == other {
                    best = Some(4);
                    break;
                }
                if close_word(root, other) || close_word(word, token) {
                    best = Some(5);
                }
            }
            best?
        } else {
            return None;
        };
        rank += score;
    }
    Some(rank)
}

impl super::Editor {
    pub(super) fn camp_count(&self) -> usize {
        self.project
            .things()
            .filter(|(_, thing)| thing.is_camp())
            .count()
    }

    pub(super) fn take_camp(&mut self, kind: CampKind) -> bool {
        if self.camp_count() >= MOST_CAMPS {
            self.say(format!(
                "На карте может быть не больше {MOST_CAMPS} лагерей"
            ));
            return false;
        }
        self.pick_camp(kind);
        true
    }

    /// Where the decoration in hand is joined to one that stands: as the makers of the game's own maps joined the two, by the ends of a set, or
    /// side to side. The nearest to the hand is taken, the first way before the others.
    pub(super) fn joint_for(&self, thing: &hots_map_project::Thing, at: hots_map_project::At) -> Option<(hots_map_project::At, hots_map_project::Angle)> {
        use hots_map_project::{joints::{catch, Pose, Standing}, Angle, At, What};
        const REACH: f64 = 0.8;
        let library = self.browser.library.as_ref()?;
        let What::Decor(decor) = &thing.what else { return None };
        let entry = library.entry(&decor.name)?;
        let own = entry.variants.iter().find(|variant| variant.number == decor.variation)?;
        let scale = decor.scale.real();
        let far = |a: At, b: At| {
            let [x, y] = a.minus(b).real();
            x.hypot(y)
        };
        let near: Vec<_> = self.project.things().filter(|(_, other)| !std::ptr::eq(*other, thing) && far(other.at, at) < 30.0)
            .filter_map(|(id, other)| if let What::Decor(decor) = &other.what { Some((id, other, decor, library.entry(&decor.name)?)) } else { None }).collect();
        let is_free = |place: At| near.iter().all(|(_, other, its, _)| its.name != decor.name || far(other.at, place) > 0.1);
        let mut best: Option<(f64, At, Angle)> = None;
        let mut offer = |gap: f64, place: At, facing: Angle| {
            if gap <= REACH && best.is_none_or(|one| gap < one.0) && is_free(place) {
                best = Some((gap, place, facing));
            }
        };
        for (_, other, its, entry) in &near {
            if (its.scale.real() / scale - 1.0).abs() > 0.03 {
                continue;
            }
            let ways = entry.variants.iter().find(|variant| variant.number == its.variation).into_iter().flat_map(|variant| &variant.meets);
            for way in ways.filter(|way| way.name == decor.name && way.number == decor.variation) {
                let [x, y] = way.at.map(|x| f64::from(x) * scale);
                let place = other.at.plus(At::of(x, y).around(At::default(), other.facing));
                // what was done a hundred times is a little nearer than what was done four times
                offer(far(place, at) - f64::from(way.times.min(100)).ln() * 0.02, place, other.facing.turned(Angle::of(f64::from(way.turn))));
            }
            // the same joint from its other side: the one that stands is where the one in hand would have its neighbour
            for way in own.meets.iter().filter(|way| way.name == its.name && way.number == its.variation) {
                let facing = other.facing.turned(Angle::of(f64::from(way.turn)).back());
                let [x, y] = way.at.map(|x| f64::from(x) * scale);
                let place = other.at.minus(At::of(x, y).around(At::default(), facing));
                offer(far(place, at) - f64::from(way.times.min(100)).ln() * 0.02, place, facing);
            }
        }
        if let Some((_, place, facing)) = best {
            return Some((place, facing));
        }
        let pose = Pose::new(at, thing.facing, scale);
        if let Some(hand) = entry.piece(decor.variation) {
            let set: Vec<_> = near.iter().filter_map(|(id, other, its, entry)| {
                let piece = entry.piece(its.variation).filter(|piece| piece.set == hand.set)?;
                Some(Standing { id: *id, piece, pose: Pose::new(other.at, other.facing, its.scale.real()) })
            }).collect();
            if let Some(joint) = catch(hand, pose, &set, 0.6) {
                return Some((joint.pose.at, joint.pose.facing));
            }
        }
        // two boxes, both straight to each other: their sides meet
        let side = own.shape.as_ref().filter(|shape| shape.is_a_block())?.sides(scale);
        near.iter().filter_map(|(_, other, its, entry)| {
            let shape = entry.variants.iter().find(|variant| variant.number == its.variation)?.shape.as_ref().filter(|shape| shape.is_a_block())?;
            let (there, turn) = (shape.sides(its.scale.real()), thing.facing.turned(other.facing.back()).degrees());
            let quarter = (turn / 90.0).round();
            if (turn - quarter * 90.0).abs() > 3.0 {
                return None;
            }
            // the box in hand as it lies in the axes of the other
            let mine = (0..(quarter as i32).rem_euclid(4)).fold(side, |[left, low, right, high], _| [-high, left, -low, right]);
            let to_it = other.facing.turned(Angle::of(90.0));
            let [x, y] = at.minus(other.at).around(At::default(), to_it.back()).real();
            let (here, mut best) = ([x, y], None::<(f64, [f64; 2])>);
            for k in 0..2 {
                for place in [there[k + 2] - mine[k], there[k] - mine[k + 2]] {
                    let across = 1 - k;
                    // along the side: its ends or its middle
                    let rows = [there[across] - mine[across], there[across + 2] - mine[across + 2], (there[across] + there[across + 2] - mine[across] - mine[across + 2]) / 2.0];
                    let row = rows.into_iter().min_by(|a, b| (a - here[across]).abs().total_cmp(&(b - here[across]).abs())).unwrap_or(here[across]);
                    let row = if (row - here[across]).abs() < 0.5 { row } else { here[across] };
                    let beside = row + mine[across] < there[across + 2] && row + mine[across + 2] > there[across];
                    let gap = (place - here[k]).abs();
                    if beside && gap < 0.4 && best.is_none_or(|one| gap < one.0) {
                        let mut new = [0.0; 2];
                        (new[k], new[across]) = (place, row);
                        best = Some((gap, new));
                    }
                }
            }
            let (gap, [x, y]) = best?;
            Some((gap, other.at.plus(At::of(x, y).around(At::default(), to_it)), other.facing.turned(Angle::of(quarter * 90.0))))
        }).filter(|one| is_free(one.1)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, place, facing)| (place, facing))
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
