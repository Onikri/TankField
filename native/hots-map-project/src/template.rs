//! What areas are begun with: a sort (forest, swamp, village) out of a family of the game's own things (gardens, docks, desert). The outline, the
//! chance and what was tuned stay when another one is laid on.
use crate::{
    area::{Area, Form, Growth, Herd, Houses, Maze, Order, Plan, Rail, Rise, Tint, Walls, Wet, Zone},
    grain::{GrainForm, Stuff},
    joints::Ends,
    place::Fixed,
    scatter::Seed,
    sculpt::{Layer, ANY},
};

/// Of one kind of decorations: the name in the data, which of its models (first, last; more of it is more often in the hand), so many cells from the
/// middle to what is hard of it.
type Kinds = &'static [(&'static str, &'static [u16], f64)];

/// Things of the game that belong together.
pub struct Family {
    pub key: &'static str,
    pub label: &'static str,
    /// The set of textures it lies on, and which of the eight are what (a new map begins with them).
    pub set: &'static str,
    pub floor: u8,
    pub around: u8,
    /// Of its trees from above.
    leaf: [u8; 3],
    grass: &'static str,
    earth: &'static str,
    mud: &'static str,
    road: &'static str,
    rock: &'static str,
    shore: &'static str,
    paved: &'static str,
    trees: Kinds,
    bushes: Kinds,
    flowers: Kinds,
    stones: Kinds,
    boulders: Kinds,
    wet: Kinds,
    houses: Kinds,
    middle: Kinds,
    props: Kinds,
    lamps: Kinds,
    tents: Kinds,
    fence: (&'static str, u16, f64),
    beasts: &'static [&'static str],
}
const TREES_LEAF: Kinds = &[("Storm_Doodad_KingsCrest_Gardens_Tree_A", &[0, 1, 2, 3, 4, 5, 6, 7], 1.7), ("Storm_Doodad_KingsCrest_Gardens_Tree", &[0, 3, 5, 7], 1.7)];
const STONES: Kinds = &[("Storm_Doodad_KingsCrest_BigChunkyRock", &[2, 3, 4, 5], 0.6)];
const BOULDERS: Kinds = &[("Storm_Doodad_KingsCrest_BigChunkyRock", &[0, 1, 3, 5], 1.0)];
const REEDS: Kinds = &[("Storm_Doodad_KingsCrest_WaterPlant", &[0, 1, 2, 3, 4, 5], 0.8)];
const HOUSES: Kinds = &[("Storm_Doodad_KingsCrest_RavenCourt_House", &[0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12], 1.9), ("Storm_Doodad_KingsCrest_RavenCourt_House", &[6, 13, 14, 15], 2.9)];
const PROPS: Kinds = &[
    ("Storm_Doodad_KingsCrest_Barrel", &[0, 1, 2, 3, 4, 5], 0.4), ("Storm_Doodad_KingsCrest_Cart", &[0, 1, 2, 3], 1.4), ("Storm_Doodad_KingsCrest_Wagon", &[0, 1], 1.4),
    ("Storm_Doodad_KingsCrest_Lumber", &[0, 1, 3], 0.9), ("Storm_Doodad_KingsCrest_WoodPiles", &[0, 1, 2], 1.1), ("Storm_Doodad_KingsCrest_RavenCourt_Haybale", &[0, 1, 2], 0.9),
];
const LAMPS: Kinds = &[("Storm_Doodad_KingsCrest_Lamp", &[0, 1, 2, 3], 0.3)];
const TENTS: Kinds = &[("Storm_Doodad_KingsCrest_Tent", &[0, 1, 2, 3, 4, 5], 2.4)];
const FENCE: (&str, u16, f64) = ("Storm_Doodad_KingsCrest_Fence_Wood_Small", 0, 3.0);

pub const FAMILIES: [Family; 6] = [
    Family {
        key: "gardens", label: "Сады", set: "StormKingsCrestGardens", floor: 6, around: 7,
        leaf: [58, 104, 34], grass: "StormCastleWorld8", earth: "StormCastleWorld4", mud: "StormCastleWorld5", road: "StormCastleWorld4", rock: "StormCastleWorld6", shore: "StormCastleWorld5", paved: "StormCastleWorld1",
        trees: TREES_LEAF,
        bushes: &[("Storm_Doodad_KingsCrest_GardenBush", &[0, 3, 4, 5, 6, 7], 1.2), ("Storm_Doodad_KingsCrest_Bushes", &[1, 2, 3], 1.2)],
        flowers: &[("Storm_Doodad_KingsCrest_Flowers", &[0, 1, 2, 3, 4, 5, 6, 7, 10, 11], 0.4), ("Storm_Doodad_KingsCrest_Weeds", &[0, 1, 2, 3, 4], 0.4)],
        stones: STONES, boulders: BOULDERS, wet: REEDS, houses: HOUSES, middle: &[("Storm_Doodad_KingsCrest_Fountain", &[1, 2, 4], 2.8)], props: PROPS, lamps: LAMPS, tents: TENTS, fence: FENCE,
        beasts: &["StormPig"],
    },
    Family {
        key: "ravencourt", label: "Осень Вороньего двора", set: "StormKingsCrestRavenCourt", floor: 6, around: 7,
        leaf: [168, 88, 28], grass: "storm_ravencourt_8", earth: "storm_ravencourt_5", mud: "storm_ravencourt_4", road: "storm_ravencourt_5", rock: "storm_ravencourt_6", shore: "storm_ravencourt_4", paved: "storm_ravencourt_3",
        trees: &[("Storm_Doodad_KingsCrest_RavenCourt_Tree", &[0, 1, 2, 3, 4, 5, 7], 1.7)],
        bushes: &[("Storm_Doodad_KingsCrest_RavenBush", &[0, 1, 2, 3], 1.2)],
        flowers: &[("Storm_Doodad_KingsCrest_LeafPile", &[0, 1, 2, 3, 4], 0.7), ("Storm_Doodad_KingsCrest_Mushrooms", &[0, 1, 2, 6, 7, 8, 9, 10], 0.3), ("Storm_Doodad_KingsCrest_Weeds", &[4, 5, 6, 7], 0.4)],
        stones: &[("Storm_Doodad_KingsCrest_RavenCourt_BigChunkyRock", &[2, 3, 4, 5], 0.6)], boulders: &[("Storm_Doodad_KingsCrest_RavenCourt_BigChunkyRock", &[0, 1, 3, 5], 1.0)],
        wet: REEDS, houses: HOUSES, middle: &[("Storm_Doodad_KingsCrest_Fountain", &[0], 2.8)], props: PROPS, lamps: LAMPS, tents: TENTS, fence: FENCE, beasts: &["StormPig"],
    },
    Family {
        key: "docks", label: "Причалы", set: "StormKingsCrestDocks", floor: 3, around: 3,
        leaf: [84, 104, 66], grass: "storm_docks_4", earth: "storm_docks_2", mud: "storm_docks_1", road: "storm_docks_2", rock: "storm_docks_5", shore: "storm_docks_3", paved: "storm_docks_6",
        trees: &[("Storm_Doodad_KingsCrest_Docks_Tree", &[0, 1, 2, 3, 4, 5, 6, 7], 1.6)],
        bushes: &[("Storm_Doodad_KingsCrest_Docks_Bushes", &[0, 1, 2, 3], 1.2)],
        flowers: &[("Storm_Doodad_KingsCrest_Weeds", &[0, 1, 2, 3, 4, 5, 6, 7], 0.4), ("Storm_Doodad_KingsCrest_Stump", &[0, 1, 2, 4], 0.4)],
        stones: STONES, boulders: &[("Storm_Doodad_KingsCrest_ShoreRock_Medium", &[0], 1.4), ("Storm_Doodad_KingsCrest_ShoreRock_Small", &[0], 0.8)], wet: REEDS,
        houses: &[("Storm_Doodad_KingsCrest_RavenCourt_House", &[0, 1, 2, 3, 4, 5, 7, 8, 9], 1.9), ("Storm_Doodad_KingsCrest_Warehouse", &[0, 1, 2, 3, 4], 2.9)],
        middle: &[("Storm_Doodad_KingsCrest_Campfire", &[0, 1], 1.2)],
        props: &[("Storm_Doodad_KingsCrest_Cargo", &[0, 1, 2, 3, 4, 5], 1.3), ("Storm_Doodad_KingsCrest_Barrel", &[0, 1, 2, 3, 4, 5], 0.4), ("Storm_Doodad_KingsCrest_Cart", &[0, 1, 2, 3], 1.4)],
        lamps: LAMPS, tents: TENTS, fence: FENCE, beasts: &["StormCrab"],
    },
    Family {
        key: "luxoria", label: "Пустыня Люксории", set: "StormEgyptWorld", floor: 3, around: 0,
        leaf: [128, 138, 36], grass: "StormEgyptWorld6", earth: "StormEgyptWorld3", mud: "StormEgyptWorld3", road: "StormEgyptWorld8", rock: "StormEgyptWorld2", shore: "StormEgyptWorld6", paved: "StormEgyptWorld7",
        trees: &[("Storm_Doodad_Luxoria_PalmTree", &[0, 1, 2, 3], 1.4)],
        bushes: &[("Storm_Doodad_KingsCrest_GardenBush", &[2, 6, 8, 9, 10], 1.0)],
        flowers: &[("Storm_Doodad_KingsCrest_Weeds", &[4, 5, 6, 7], 0.4), ("Storm_Doodad_KingsCrest_Flowers", &[5, 6, 7], 0.4)],
        stones: &[("Storm_Doodad_KingsCrest_ChiseledRock", &[0, 1, 2, 3, 4], 0.7)], boulders: &[("Storm_Doodad_KingsCrest_ChiseledRock_Large", &[0, 1, 2, 3], 1.2), ("Storm_Doodad_KingsCrest_ShoreRock_Medium", &[0], 1.4)],
        wet: REEDS, houses: &[("Storm_Doodad_Luxoria_House_Small", &[0, 1, 2, 3, 4, 5], 2.6), ("Storm_Doodad_Luxoria_House_Small", &[6, 7, 8, 9], 3.3)],
        middle: &[("Storm_Doodad_Luxoria_Fountain", &[0, 1], 2.5), ("Storm_Doodad_Luxoria_Firepit", &[0, 1], 1.8)],
        props: &[("Storm_Doodad_KingsCrest_Barrel", &[0, 1, 2, 3, 4, 5], 0.4), ("Storm_Doodad_KingsCrest_Cart", &[0, 1, 2, 3], 1.4), ("Storm_Doodad_Luxoria_MerchantTents", &[4, 5, 6, 7, 8, 9, 10], 2.5)],
        lamps: &[("Storm_Doodad_Luxoria_Firepit", &[2], 0.8)], tents: &[("Storm_Doodad_Luxoria_MerchantTents", &[4, 5, 7, 8, 10], 2.5)], fence: ("Storm_Doodad_KingsCrest_GnarledFence", 1, 3.0), beasts: &["StormLuxoriaSandScarab"],
    },
    Family {
        key: "crypts", label: "Подземелье и кристаллы", set: "StormLuxoriaCrypts", floor: 2, around: 3,
        leaf: [88, 70, 150], grass: "Storm_LuxCrypt_2", earth: "Storm_LuxCrypt_3", mud: "Storm_LuxCrypt_2", road: "Storm_LuxCrypt_8", rock: "Storm_LuxCrypt_4", shore: "Storm_LuxCrypt_8", paved: "Storm_LuxCrypt_5",
        trees: &[("Storm_Doodad_KingsCrest_MineCrystals", &[3, 4, 5, 6], 1.5), ("Storm_Doodad_KingsCrest_Tree_Gnarled", &[0], 1.6)],
        bushes: &[("Storm_Doodad_KingsCrest_MineCrystals", &[0, 1, 2], 0.7)], flowers: &[("Storm_Doodad_KingsCrest_Mushrooms", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.3)],
        stones: &[("Storm_Doodad_KingsCrest_RavenCourt_BigChunkyRock", &[2, 3, 4, 5], 0.6)], boulders: &[("Storm_Doodad_KingsCrest_RavenCourt_BigChunkyRock", &[0, 1, 3, 5], 1.0), ("Storm_Doodad_KingsCrest_ChiseledRock_Large", &[0, 1, 2, 3], 1.2)],
        wet: &[("Storm_Doodad_KingsCrest_Mushrooms", &[3, 4, 5, 6, 7], 0.3)], houses: &[("Storm_Doodad_Luxoria_House_Small", &[0, 1, 2, 3, 4, 5], 2.6)],
        middle: &[("Storm_Doodad_Luxoria_Firepit", &[0, 1], 1.8)], props: PROPS, lamps: &[("Storm_Doodad_Luxoria_Firepit", &[2], 0.8)], tents: TENTS, fence: ("Storm_Doodad_KingsCrest_GnarledFence", 1, 3.0), beasts: &["LuxoriaBeetle"],
    },
    Family {
        key: "winter", label: "Зима", set: "StormKingsCrestWinterRavenCourt", floor: 5, around: 5,
        leaf: [92, 110, 92], grass: "storm_winterravencourt_6", earth: "storm_winterravencourt_5", mud: "storm_winterravencourt_4", road: "storm_winterravencourt_5", rock: "storm_winterravencourt_8", shore: "storm_winterravencourt_4", paved: "storm_winterravencourt_3",
        trees: &[("Storm_Doodad_KingsCrest_Docks_Tree", &[0, 1, 2, 3, 4], 1.6), ("Storm_Doodad_KingsCrest_RavenCourt_Tree", &[6, 8], 1.0)],
        bushes: &[("Storm_Doodad_KingsCrest_Docks_Bushes", &[1, 2, 3], 1.2)], flowers: &[("Storm_Doodad_KingsCrest_Stump", &[0, 1, 2, 3, 4], 0.4), ("Storm_Doodad_KingsCrest_Weeds", &[4, 5, 6, 7], 0.4)],
        stones: STONES, boulders: BOULDERS, wet: REEDS, houses: HOUSES, middle: &[("Storm_Doodad_KingsCrest_Campfire", &[0, 1], 1.2)], props: PROPS, lamps: LAMPS, tents: TENTS, fence: FENCE, beasts: &["StormPig"],
    },
];
impl Family {
    pub fn of(key: &str) -> &'static Self {
        FAMILIES.iter().find(|family| family.key == key).unwrap_or(&FAMILIES[0])
    }
    /// The texture of its ground for a paint's stuff.
    pub fn texture(&self, stuff: Stuff) -> &'static str {
        match stuff {
            Stuff::Grass => self.grass,
            Stuff::Earth => self.earth,
            Stuff::Mud => self.mud,
            Stuff::Road => self.road,
            Stuff::Rock => self.rock,
            Stuff::Shore => self.shore,
            Stuff::Paved => self.paved,
        }
    }
    /// What the client falls back to where the map's own list has not the texture itself: of what each is made, as the game's data has it.
    pub fn stuffs(&self) -> [(&'static str, &'static [&'static str]); 7] {
        [
            (self.grass, &["Трава", "Земля", "Песок"]), (self.earth, &["Земля", "Песок", "Камень"]), (self.mud, &["Земля", "Песок", "Камень"]), (self.road, &["Земля", "Песок", "Камень"]),
            (self.rock, &["Камень", "Земля"]), (self.shore, &["Песок", "Земля", "Камень"]), (self.paved, &["Камень", "Дерево", "Земля"]),
        ]
    }
    /// What its open ground looks like: grass and bare earth in spots, wet hollows, rock where it is steep, stones on what stands high.
    pub fn dress(&self) -> Vec<Layer> {
        let of = |texture: &str| Layer { texture: texture.to_owned(), ..Layer::default() };
        let mut all = vec![
            Layer { share: 0.5, size: 20.0, soft: 0.8, ..of(self.grass) },
            Layer { share: 0.3, size: 11.0, soft: 0.7, force: 0.9, ..of(self.earth) },
            Layer { hollow: 0.8, soft: 0.6, force: 0.85, ..of(self.mud) },
            Layer { steep: [0.75, ANY[1]], soft: 0.45, ..of(self.rock) },
        ];
        // one texture twice would only be the stronger one
        all.dedup_by(|a, b| a.texture == b.texture);
        all
    }
    /// How large a thing of it is from above, and its color there.
    pub(crate) fn look(&self, name: &str) -> (f64, [u8; 3]) {
        let is = |kinds: Kinds| kinds.iter().any(|one| one.0 == name);
        let dark = |c: [u8; 3], by: f64| c.map(|c| (f64::from(c) * by) as u8);
        match name {
            _ if name.contains("House") || name.contains("Warehouse") => (2.4, if self.key == "luxoria" { [206, 164, 98] } else { [82, 108, 136] }),
            _ if name.contains("Tent") => (2.2, [190, 96, 66]),
            _ if name.contains("Tree") => (1.9, self.leaf),
            _ if is(self.trees) => (1.6, self.leaf),
            _ if name.contains("ush") => (1.0, dark(self.leaf, 0.82)),
            _ if name.contains("Rock") => (0.9, [122, 122, 126]),
            _ if name.contains("Fountain") => (2.4, [150, 178, 196]),
            _ if name.contains("fire") || name.contains("Fire") => (0.8, [255, 170, 60]),
            _ if name.contains("Lamp") => (0.3, [255, 224, 130]),
            _ if name.contains("Fence") => (0.35, [112, 82, 54]),
            _ if name.contains("WaterPlant") => (0.6, [110, 150, 60]),
            _ => (0.3, [150, 130, 90]),
        }
    }
    pub(crate) fn shore(&self) -> &'static str {
        self.shore
    }
    pub(crate) fn way(&self) -> &'static str {
        self.road
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Forest,
    Grove,
    Meadow,
    Mountains,
    Hills,
    Plateau,
    Rocks,
    Caves,
    Chasm,
    Swamp,
    Lake,
    Village,
    Town,
    Camp,
    Dunes,
    Terraces,
    Crater,
    Crystals,
    DeadWood,
    Islands,
    Oasis,
    Orchard,
    Field,
    Park,
    Maze,
    Graveyard,
    Ruins,
    Circle,
    Market,
    Fort,
    Mine,
}
impl Sort {
    /// The word in the files, the name, what it is in a few words.
    pub const ALL: [(Self, &'static str, &'static str, &'static str); 31] = [
        (Self::Forest, "forest", "Лес", "Густой, насквозь не пройти: дороги прорубают просеку"), (Self::Grove, "grove", "Роща", "Редкие деревья и цветы, ходить можно"),
        (Self::Meadow, "meadow", "Луг", "Трава, цветы, кусты"), (Self::Mountains, "mountains", "Горы", "Хребты, размытые водой; дорога проложит перевал"),
        (Self::Hills, "hills", "Холмы", "Пологие, по ним ходят"),
        (Self::Plateau, "plateau", "Плато", "Высокая площадка со скалами вокруг, наверх ведут спуски"), (Self::Rocks, "rocks", "Камни", "Россыпь валунов и щебень"),
        (Self::Caves, "caves", "Ущелья", "Стены с проходами, все проходы связаны"), (Self::Chasm, "chasm", "Пропасть", "Отвесный провал: вниз не сойти, только обойти"),
        (Self::Swamp, "swamp", "Болото", "Лужи, камыш, кривые деревья; вброд пройти можно"),
        (Self::Lake, "lake", "Озеро", "Вода с камышом у берега"), (Self::Village, "village", "Посёлок", "Дома вокруг площади, забор"),
        (Self::Town, "town", "Город", "Улицы вдоль и поперёк, фонари"), (Self::Camp, "camp", "Стоянка", "Палатки у костра"),
        (Self::Dunes, "dunes", "Дюны", "Песчаные гряды: пологие с одной стороны, крутые с другой"), (Self::Terraces, "terraces", "Уступы", "Ступени к середине, наверху ровная площадка"),
        (Self::Crater, "crater", "Кратер", "Вал по кругу, внутри выжженная чаша"), (Self::Crystals, "crystals", "Кристаллы", "Друзы кристаллов на треснувшей земле"),
        (Self::DeadWood, "deadwood", "Вырубка", "Пни, поленницы и брёвна"),
        (Self::Islands, "islands", "Острова", "Мелкая вода, над ней куски суши с деревьями"), (Self::Oasis, "oasis", "Оазис", "Пруд, вокруг него кольцо деревьев"),
        (Self::Orchard, "orchard", "Фруктовый сад", "Деревья ровными рядами"), (Self::Field, "field", "Поле", "Борозды, ряды урожая, пугало, ограда"),
        (Self::Park, "park", "Парк", "Фонтан, кольца изгородей, скамьи"), (Self::Maze, "maze", "Лабиринт", "Из живых изгородей: путь есть всегда, выхода два"),
        (Self::Graveyard, "graveyard", "Кладбище", "Ряды могил, кривые деревья, склеп"), (Self::Ruins, "ruins", "Руины", "Обвалившиеся стены комнат, плиты в трещинах"),
        (Self::Circle, "circle", "Каменный круг", "Древние камни вокруг алтаря"),
        (Self::Market, "market", "Рынок", "Прилавки и шатры вокруг площади"), (Self::Fort, "fort", "Форт", "Палатки и пушки за частоколом"), (Self::Mine, "mine", "Прииск", "Рельсы, вагонетки, крепь и породы"),
    ];
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.iter().find(|one| one.1 == key).map(|one| one.0)
    }
    pub fn key(self) -> &'static str {
        Self::ALL.iter().find(|one| one.0 == self).map_or("", |one| one.1)
    }
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|one| one.0 == self).map_or("", |one| one.2)
    }
}

fn seeds(kinds: Kinds) -> Vec<Seed> {
    kinds.iter().flat_map(|(name, models, radius)| models.iter().map(move |variation| Seed { name: (*name).to_owned(), variation: *variation, radius: *radius })).collect()
}
fn grows(kinds: Kinds, every: f64, share: f64, clumps: f64, zone: Zone) -> Growth {
    Growth { seeds: seeds(kinds), every: Fixed::of(every), share: Fixed::of(share), clumps: Fixed::of(clumps), zone, ..Growth::default() }
}
fn tint(texture: &str, share: f64, size: f64, zone: Zone) -> Tint {
    Tint { texture: texture.to_owned(), share: Fixed::of(share), size: Fixed::of(size), zone, ..Tint::default() }
}
/// The same in an order: rows, or rings, so far from each other.
fn stands(kinds: Kinds, order: Order, every: f64, aisle: f64, share: f64, zone: Zone) -> Growth {
    Growth { order, aisle: Fixed::of(aisle), is_turned: false, clumps: Fixed(0), sizes: [Fixed::of(0.95), Fixed::of(1.08)], ..grows(kinds, every, share, 0.0, zone) }
}
fn lies(texture: &str, grain: GrainForm, share: f64, size: f64, zone: Zone) -> Tint {
    Tint { grain, ..tint(texture, share, size, zone) }
}
const HEDGES: Kinds = &[("Storm_Doodad_KingsCrest_GardenHedges", &[2, 3], 1.2)];
const TOMBS: Kinds = &[("Storm_Doodad_KingsCrest_TombStones", &[0, 1, 2, 3, 4, 5], 0.8)];
const DEAD_TREES: Kinds = &[("Storm_Doodad_KingsCrest_Tree_Gnarled", &[0], 1.6)];
const CRYSTALS: Kinds = &[("Storm_Doodad_KingsCrest_MineCrystals", &[3, 4, 5, 6], 1.5)];
const SMALL_CRYSTALS: Kinds = &[("Storm_Doodad_KingsCrest_MineCrystals", &[0, 1, 2, 7, 8, 9, 10, 11, 12], 0.7)];
/// An area of that sort without an outline: `Area::round`, or points, give it one.
pub fn area(sort: Sort, family: &Family) -> Area {
    let f = Fixed::of;
    let herds = |many: u8| family.beasts.iter().map(|unit| Herd { unit: (*unit).to_owned(), many }).collect();
    let base = Area { look: sort.key().to_owned(), family: family.key.to_owned(), is_bent: true, rough: f(1.2), seed: 1, ..Area::default() };
    let houses = |plan: Plan, kinds: Kinds| Houses {
        plan, seeds: seeds(kinds), every: f(0.8), width: f(4.0), road: family.road.to_owned(), middle: seeds(family.middle), props: seeds(family.props), many: 3, lamps: seeds(family.lamps),
        fence: Some(Rail { name: family.fence.0.to_owned(), variation: family.fence.1, ends: None::<Ends>, step: Some(f(family.fence.2)) }),
    };
    match sort {
        Sort::Forest => Area {
            is_shut: true, tints: vec![tint(family.mud, 0.75, 6.0, Zone::All), tint(family.grass, 0.4, 4.0, Zone::Edge)],
            growth: vec![grows(family.trees, 3.4, 0.95, 0.1, Zone::All), grows(family.bushes, 2.6, 0.5, 0.5, Zone::Edge), grows(family.flowers, 1.8, 0.25, 0.7, Zone::Edge)], ..base
        },
        Sort::Grove => Area {
            tints: vec![tint(family.grass, 0.8, 7.0, Zone::All), tint(family.earth, 0.2, 5.0, Zone::Middle)],
            growth: vec![grows(family.trees, 5.5, 0.6, 0.5, Zone::All), grows(family.bushes, 4.0, 0.25, 0.6, Zone::All), grows(family.flowers, 1.8, 0.3, 0.8, Zone::All)], herds: herds(2), ..base
        },
        Sort::Meadow => Area {
            tints: vec![tint(family.grass, 0.85, 9.0, Zone::All)],
            growth: vec![grows(family.flowers, 1.4, 0.55, 0.8, Zone::All), grows(family.bushes, 5.0, 0.3, 0.5, Zone::All)], herds: herds(3), ..base
        },
        Sort::Mountains => Area {
            is_shut: true, rough: f(1.6), land: Rise { form: Form::Peaks, height: f(3.0), slope: f(7.0), size: f(11.0), wear: f(0.45), walls: Walls::Rock, ..Rise::default() },
            tints: vec![tint(family.earth, 1.0, 6.0, Zone::All), tint(family.rock, 1.0, 6.0, Zone::Steep), tint(family.grass, 0.5, 5.0, Zone::Flat)],
            growth: vec![grows(family.boulders, 3.2, 0.55, 0.3, Zone::Steep), grows(family.trees, 4.5, 0.35, 0.5, Zone::Flat), grows(family.stones, 2.0, 0.3, 0.6, Zone::Edge)], ..base
        },
        Sort::Hills => Area {
            land: Rise { form: Form::Hills, height: f(1.4), slope: f(7.0), size: f(11.0), ..Rise::default() }, tints: vec![tint(family.grass, 0.7, 6.0, Zone::All)],
            growth: vec![grows(family.flowers, 2.0, 0.35, 0.7, Zone::All), grows(family.trees, 8.0, 0.35, 0.4, Zone::All), grows(family.stones, 4.0, 0.2, 0.5, Zone::Steep)], ..base
        },
        Sort::Plateau => Area {
            land: Rise { is_level: true, slope: f(3.0), walls: Walls::Rock, ways: 2, wide: f(6.0), ..Rise::default() },
            tints: vec![tint(family.grass, 0.6, 6.0, Zone::All), tint(family.earth, 0.3, 5.0, Zone::Middle)],
            growth: vec![grows(family.flowers, 1.8, 0.3, 0.7, Zone::Flat), grows(family.trees, 7.0, 0.3, 0.4, Zone::Flat), grows(family.stones, 2.2, 0.3, 0.6, Zone::Edge)], ..base
        },
        Sort::Rocks => Area {
            tints: vec![tint(family.earth, 0.8, 5.0, Zone::All), tint(family.rock, 0.35, 4.0, Zone::All)],
            growth: vec![grows(family.boulders, 3.4, 0.6, 0.5, Zone::All), grows(family.stones, 1.6, 0.45, 0.6, Zone::All)], ..base
        },
        Sort::Caves => Area {
            is_shut: true, land: Rise { form: Form::Caves, height: f(1.5), slope: f(2.0), size: f(7.0), walls: Walls::Rock, ..Rise::default() },
            tints: vec![tint(family.earth, 1.0, 5.0, Zone::All), tint(family.rock, 1.0, 5.0, Zone::Steep)],
            growth: vec![grows(family.boulders, 3.0, 0.5, 0.3, Zone::Steep), grows(family.stones, 2.0, 0.25, 0.5, Zone::Flat), grows(family.flowers, 2.2, 0.2, 0.7, Zone::Flat)], ..base
        },
        Sort::Chasm => Area {
            is_shut: true, rough: f(1.6), land: Rise { height: f(-1.0), slope: f(4.0), walls: Walls::Rock, ..Rise::default() },
            tints: vec![tint(family.earth, 1.0, 5.0, Zone::All), tint(family.rock, 1.0, 5.0, Zone::Steep), tint(family.rock, 0.4, 4.0, Zone::Middle)],
            growth: vec![grows(family.boulders, 3.6, 0.35, 0.4, Zone::Middle), grows(family.stones, 2.2, 0.35, 0.6, Zone::All)], ..base
        },
        Sort::Swamp => Area {
            rough: f(1.5), water: Some(Wet { look: "KingsCrestGardens".to_owned(), surface: f(7.55), depth: f(0.35), share: f(0.42), size: f(9.0) }), land: Rise { slope: f(3.0), ..Rise::default() },
            tints: vec![tint(family.mud, 1.0, 6.0, Zone::All), tint(family.grass, 0.4, 4.0, Zone::Dry)],
            growth: vec![grows(REEDS, 1.7, 0.75, 0.4, Zone::Shore), grows(family.wet, 2.6, 0.35, 0.6, Zone::Wet), grows(&[("Storm_Doodad_KingsCrest_Tree_Gnarled", &[0], 1.6)], 7.0, 0.6, 0.2, Zone::Dry), grows(&[("Storm_Doodad_KingsCrest_Mushrooms", &[6, 7, 8, 9, 10], 0.4)], 2.0, 0.3, 0.8, Zone::Dry), grows(family.bushes, 3.6, 0.35, 0.5, Zone::Dry)], ..base
        },
        Sort::Lake => Area {
            is_shut: true, water: Some(Wet { look: "KingsCrestGardens".to_owned(), surface: f(7.4), depth: f(1.6), share: f(1.0), size: f(9.0) }), land: Rise { slope: f(4.0), ..Rise::default() },
            tints: vec![tint(family.shore, 1.0, 5.0, Zone::All)],
            growth: vec![grows(REEDS, 1.8, 0.45, 0.7, Zone::Shore), grows(&[("Storm_Doodad_KingsCrest_WaterPlant", &[8, 9, 10, 11], 0.7)], 3.5, 0.3, 0.7, Zone::Wet)], ..base
        },
        Sort::Village => Area {
            rough: f(0.6), land: Rise { is_level: true, ..Rise::default() }, houses: Some(houses(Plan::Round, family.houses)), tints: vec![tint(family.earth, 0.45, 5.0, Zone::Middle)],
            growth: vec![grows(family.bushes, 4.0, 0.25, 0.4, Zone::Edge), grows(family.flowers, 2.0, 0.25, 0.7, Zone::All), grows(family.trees, 7.0, 0.35, 0.2, Zone::Edge)], herds: herds(3), ..base
        },
        Sort::Town => Area {
            rough: f(0.6), land: Rise { is_level: true, ..Rise::default() }, houses: Some(Houses { road: family.paved.to_owned(), width: f(4.5), fence: None, ..houses(Plan::Blocks, family.houses) }),
            tints: vec![tint(family.earth, 0.8, 5.0, Zone::All)], growth: vec![grows(family.bushes, 4.5, 0.2, 0.3, Zone::Edge)], ..base
        },
        Sort::Camp => Area {
            rough: f(0.6), houses: Some(Houses { road: String::new(), width: f(3.0), every: f(1.2), middle: seeds(&[("Storm_Doodad_KingsCrest_Campfire", &[0, 1], 1.2)]), lamps: Vec::new(), fence: None, many: 2, ..houses(Plan::Round, family.tents) }),
            tints: vec![tint(family.earth, 0.7, 4.0, Zone::Middle)], growth: vec![grows(family.stones, 3.0, 0.3, 0.4, Zone::Edge)], ..base
        },
        Sort::Dunes => Area {
            land: Rise { form: Form::Dunes, height: f(1.6), slope: f(6.0), size: f(9.0), ..Rise::default() },
            tints: vec![tint(family.shore, 1.0, 6.0, Zone::All), lies(family.earth, GrainForm::Waves, 0.35, 1.3, Zone::All)],
            growth: vec![grows(family.stones, 6.0, 0.25, 0.7, Zone::All), grows(family.flowers, 3.5, 0.2, 0.8, Zone::Flat)], ..base
        },
        Sort::Terraces => Area {
            rough: f(0.8), land: Rise { form: Form::Steps, height: f(3.0), slope: f(1.6), size: f(5.0), ..Rise::default() },
            tints: vec![tint(family.grass, 1.0, 6.0, Zone::Flat), tint(family.rock, 1.0, 6.0, Zone::Steep)],
            growth: vec![grows(family.flowers, 1.7, 0.4, 0.7, Zone::Flat), grows(family.bushes, 3.6, 0.35, 0.5, Zone::Flat), grows(family.stones, 1.8, 0.3, 0.5, Zone::Steep), stands(family.trees, Order::Middle, 4.0, 0.0, 1.0, Zone::All)], ..base
        },
        Sort::Crater => Area {
            rough: f(1.4), land: Rise { form: Form::Crater, height: f(1.5), slope: f(4.0), size: f(5.0), ..Rise::default() },
            tints: vec![tint(family.earth, 1.0, 5.0, Zone::All), tint(family.rock, 0.8, 3.0, Zone::Steep), lies(family.mud, GrainForm::Cracks, 0.45, 2.2, Zone::Middle)],
            growth: vec![grows(family.boulders, 3.0, 0.5, 0.3, Zone::Edge), grows(family.stones, 1.7, 0.35, 0.5, Zone::All)], ..base
        },
        Sort::Crystals => Area {
            tints: vec![tint(family.rock, 1.0, 5.0, Zone::All), lies(family.mud, GrainForm::Cracks, 0.4, 2.4, Zone::All)],
            growth: vec![grows(CRYSTALS, 5.0, 0.6, 0.6, Zone::All), grows(SMALL_CRYSTALS, 2.0, 0.45, 0.8, Zone::All), grows(family.stones, 3.0, 0.3, 0.5, Zone::Edge)], ..base
        },
        Sort::DeadWood => Area {
            tints: vec![tint(family.earth, 1.0, 5.0, Zone::All), lies(family.mud, GrainForm::Ruts, 0.5, 3.0, Zone::Middle), lies(family.grass, GrainForm::Specks, 0.5, 1.4, Zone::All)],
            growth: vec![
                grows(&[("Storm_Doodad_KingsCrest_Stump", &[0, 1, 2, 3, 4], 0.4)], 2.0, 0.6, 0.3, Zone::All), grows(&[("Storm_Doodad_KingsCrest_WoodPiles", &[0, 1, 2, 3], 1.2), ("Storm_Doodad_KingsCrest_LumberPiles", &[0, 1, 2], 1.1), ("Storm_Doodad_KingsCrest_Lumber", &[0, 1, 2, 3], 0.9)], 6.0, 0.6, 0.3, Zone::Middle),
                grows(family.trees, 5.0, 0.5, 0.4, Zone::Edge),
            ], ..base
        },
        Sort::Islands => Area {
            rough: f(1.5), water: Some(Wet { look: "KingsCrestGardens".to_owned(), surface: f(7.5), depth: f(0.7), share: f(0.68), size: f(12.0) }), land: Rise { slope: f(3.0), ..Rise::default() },
            tints: vec![tint(family.shore, 1.0, 5.0, Zone::All), tint(family.grass, 1.0, 5.0, Zone::Dry)],
            growth: vec![grows(family.trees, 4.0, 0.7, 0.2, Zone::Dry), grows(family.bushes, 2.8, 0.4, 0.4, Zone::Dry), grows(REEDS, 2.0, 0.35, 0.7, Zone::Shore), grows(family.boulders, 5.0, 0.2, 0.5, Zone::Wet)], ..base
        },
        // a hollow with water in its middle only
        Sort::Oasis => Area {
            rough: f(0.9), water: Some(Wet { look: "KingsCrestGardens".to_owned(), surface: f(7.4), depth: f(1.2), share: f(1.0), size: f(9.0) }), land: Rise { slope: f(9.0), ..Rise::default() },
            tints: vec![tint(family.shore, 1.0, 5.0, Zone::All), tint(family.grass, 0.8, 4.0, Zone::Dry)],
            growth: vec![grows(family.trees, 3.4, 0.75, 0.2, Zone::Edge), grows(family.bushes, 2.6, 0.45, 0.4, Zone::Edge), grows(REEDS, 1.7, 0.5, 0.6, Zone::Shore), grows(&[("Storm_Doodad_KingsCrest_WaterPlant", &[8, 9, 10, 11], 0.7)], 3.0, 0.35, 0.7, Zone::Wet)], ..base
        },
        Sort::Orchard => Area {
            rough: f(0.3), tints: vec![tint(family.grass, 1.0, 6.0, Zone::All), lies(family.earth, GrainForm::Spots, 0.3, 3.0, Zone::All)],
            growth: vec![Growth { with: seeds(&[("Storm_Doodad_KingsCrest_Tree_Fruit", &[0, 1, 4, 5, 8, 9], 1.4)]), ..stands(&[("Storm_Doodad_KingsCrest_Gardens_Tree", &[0, 1, 2, 3, 4, 5], 1.6)], Order::Rows, 4.6, 5.2, 0.96, Zone::All) }, grows(family.flowers, 2.2, 0.3, 0.7, Zone::All), grows(&[("Storm_Doodad_KingsCrest_Barrel", &[0, 1, 2], 0.4), ("Storm_Doodad_KingsCrest_Crates", &[0, 1, 6], 0.8)], 9.0, 0.3, 0.0, Zone::All)], herds: herds(2), ..base
        },
        Sort::Field => Area {
            rough: f(0.2), is_bent: false, tints: vec![tint(family.earth, 1.0, 6.0, Zone::All), lies(family.mud, GrainForm::Waves, 0.5, 1.6, Zone::All)],
            growth: vec![
                stands(&[("Storm_Doodad_KingsCrest_Scarecrow", &[0, 1, 2], 1.0)], Order::Middle, 3.0, 0.0, 1.0, Zone::All),
                stands(&[("Storm_Doodad_KingsCrest_Harvest", &[0, 1, 2, 3, 4, 5, 6, 7, 8], 0.6)], Order::Rows, 1.5, 2.6, 0.92, Zone::All), grows(&[("Storm_Doodad_KingsCrest_Pumpkins", &[0, 1, 2, 3, 4, 5, 6], 0.4)], 3.0, 0.35, 0.8, Zone::All),
            ], ..base
        },
        Sort::Park => Area {
            rough: f(0.3), tints: vec![tint(family.grass, 1.0, 6.0, Zone::All), lies(family.paved, GrainForm::Joints, 0.9, 1.6, Zone::Middle)],
            growth: vec![
                stands(family.middle, Order::Middle, 6.0, 0.0, 1.0, Zone::All), stands(&[("Storm_Doodad_KingsCrest_Bench", &[0, 1], 1.2)], Order::Rings, 7.0, 6.0, 0.8, Zone::Middle), Growth { turn: f(90.0), ..stands(HEDGES, Order::Rings, 3.6, 9.0, 0.85, Zone::Edge) },
                grows(family.flowers, 1.5, 0.45, 0.8, Zone::Edge), grows(family.trees, 6.0, 0.4, 0.2, Zone::Edge), grows(LAMPS, 9.0, 0.6, 0.0, Zone::Middle),
            ], ..base
        },
        Sort::Maze => Area {
            rough: f(0.0), maze: Some(Maze { seeds: seeds(HEDGES), long: f(2.9), turn: f(0.0), wide: 2, ..Maze::default() }),
            tints: vec![tint(family.paved, 1.0, 6.0, Zone::All), lies(family.grass, GrainForm::Spots, 0.4, 3.0, Zone::All)], growth: vec![grows(family.flowers, 3.0, 0.2, 0.6, Zone::All)], ..base
        },
        Sort::Graveyard => Area {
            rough: f(0.5), tints: vec![tint(family.mud, 0.8, 6.0, Zone::All), lies(family.grass, GrainForm::Spots, 0.4, 2.2, Zone::All)],
            growth: vec![
                stands(&[("Storm_Doodad_KingsCrest_Mausoleum", &[0], 2.4)], Order::Middle, 8.0, 0.0, 1.0, Zone::All), stands(TOMBS, Order::Rows, 3.0, 4.0, 0.82, Zone::All),
                grows(DEAD_TREES, 9.0, 0.6, 0.2, Zone::Edge), grows(&[("Storm_Doodad_KingsCrest_Candles", &[0, 1, 2, 3, 4], 0.3), ("Storm_Doodad_KingsCrest_SkullPiles_Mine", &[0, 1, 2], 0.4)], 3.4, 0.35, 0.4, Zone::All),
                grows(&[("Storm_Doodad_KingsCrest_Weeds", &[0, 1, 2, 3, 4, 5, 6, 7], 0.4)], 1.7, 0.35, 0.8, Zone::All),
            ], ..base
        },
        Sort::Ruins => Area {
            rough: f(0.4),
            maze: Some(Maze { seeds: seeds(&[("Storm_Doodad_KingsCrest_Fence_Stone", &[18, 19, 20, 21, 22, 23], 1.5)]), long: f(6.2), turn: f(0.0), wide: 1, has_rooms: true, fallen: f(0.42) }),
            tints: vec![tint(family.earth, 1.0, 6.0, Zone::All), lies(family.paved, GrainForm::Spots, 0.6, 5.0, Zone::All), lies(family.mud, GrainForm::Joints, 0.35, 1.8, Zone::All), lies(family.grass, GrainForm::Spots, 0.35, 2.4, Zone::All)],
            growth: vec![
                grows(&[("Storm_Doodad_KingsCrest_Pillars", &[0, 1, 2, 3], 0.8), ("Storm_Doodad_KingsCrest_ChiseledRock_Large", &[0, 1, 2, 3], 1.1)], 7.0, 0.5, 0.2, Zone::All), grows(&[("Storm_Doodad_KingsCrest_ChiseledRock", &[0, 1, 2, 3, 4], 0.6), ("Storm_Doodad_KingsCrest_ChiseledRock_Small", &[0, 1, 2, 3, 4], 0.4)], 2.2, 0.45, 0.6, Zone::All),
                grows(family.bushes, 5.0, 0.3, 0.4, Zone::All), grows(&[("Storm_Doodad_KingsCrest_Weeds", &[0, 1, 2, 3, 4, 5, 6, 7], 0.4)], 1.8, 0.35, 0.8, Zone::All),
            ], ..base
        },
        Sort::Circle => Area {
            rough: f(0.6), tints: vec![tint(family.grass, 1.0, 6.0, Zone::All), lies(family.rock, GrainForm::Joints, 0.6, 1.7, Zone::Middle)],
            growth: vec![
                stands(&[("Storm_Doodad_KingsCrest_AltarOfSwords", &[0, 1], 1.2)], Order::Middle, 4.0, 0.0, 1.0, Zone::All), Growth { sizes: [f(1.0), f(1.35)], ..stands(&[("Storm_Doodad_KingsCrest_RavenCourt_WatchTowerPillar", &[0, 1, 2, 3], 1.1)], Order::Rings, 5.2, 7.0, 0.9, Zone::All) },
                grows(family.stones, 3.4, 0.3, 0.5, Zone::Edge), grows(family.flowers, 2.0, 0.35, 0.8, Zone::Edge),
            ], ..base
        },
        Sort::Market => Area {
            rough: f(0.5), land: Rise { is_level: true, ..Rise::default() },
            houses: Some(Houses { road: family.paved.to_owned(), width: f(4.0), every: f(0.6), fence: None, many: 4, ..houses(Plan::Round, if family.key == "luxoria" || family.key == "crypts" { family.tents } else { &[("Storm_Doodad_KingsCrest_Bazaar", &[0, 1, 2, 3, 4, 5, 6], 2.1)] }) }),
            tints: vec![tint(family.earth, 0.7, 5.0, Zone::All), lies(family.paved, GrainForm::Joints, 0.8, 1.6, Zone::Middle)], growth: vec![grows(&[("Storm_Doodad_KingsCrest_Pumpkins", &[0, 1, 2, 3, 4, 5, 6], 0.4), ("Storm_Doodad_KingsCrest_FlowerPots", &[0, 1, 2, 3], 0.3)], 3.0, 0.3, 0.6, Zone::All)], ..base
        },
        Sort::Fort => Area {
            rough: f(0.0), is_bent: false, land: Rise { is_level: true, ..Rise::default() },
            houses: Some(Houses {
                every: f(1.4), width: f(4.0), middle: seeds(&[("Storm_Doodad_KingsCrest_Campfire", &[1], 1.2)]), many: 3,
                props: seeds(&[("Storm_Doodad_KingsCrest_Weaponracks", &[0, 1, 2, 3, 4, 5], 1.0), ("Storm_Doodad_KingsCrest_Cannons_Medium", &[0, 1, 5, 6], 1.3), ("Storm_Doodad_KingsCrest_AmmoStacks", &[0, 1, 2], 0.7), ("Storm_Doodad_KingsCrest_Crates_Armory", &[0, 1, 2], 0.9), ("Storm_Doodad_KingsCrest_ArrowTarget", &[0, 1], 0.7)]),
                fence: Some(Rail { name: "Storm_Doodad_KingsCrest_Fence_Wood_Tall".to_owned(), variation: 0, ends: None, step: Some(f(5.8)) }), ..houses(Plan::Street, family.tents)
            }),
            tints: vec![tint(family.earth, 1.0, 5.0, Zone::All), lies(family.mud, GrainForm::Spots, 0.4, 2.4, Zone::Middle)], growth: vec![grows(family.stones, 4.0, 0.25, 0.4, Zone::All)], ..base
        },
        Sort::Mine => Area {
            tints: vec![tint(family.earth, 1.0, 5.0, Zone::All), lies(family.rock, GrainForm::Specks, 0.7, 0.9, Zone::All), tint(family.rock, 0.4, 4.0, Zone::Edge)],
            growth: vec![
                stands(&[("Storm_Doodad_KingsCrest_GoldMine", &[0], 3.4)], Order::Middle, 9.0, 0.0, 1.0, Zone::All), stands(&[("Storm_Doodad_KingsCrest_MineTracks", &[1], 1.8)], Order::Rows, 3.9, 11.0, 0.95, Zone::All),
                grows(&[("Storm_Doodad_KingsCrest_MineCart", &[0, 1], 1.1), ("Storm_Doodad_KingsCrest_MineSupportBeam", &[0, 1, 2, 3], 1.0)], 6.0, 0.55, 0.2, Zone::All), grows(SMALL_CRYSTALS, 3.0, 0.4, 0.7, Zone::Edge), grows(family.boulders, 3.6, 0.5, 0.4, Zone::Edge),
                grows(&[("Storm_Doodad_KingsCrest_LumberPiles", &[0, 1, 2], 1.1), ("Storm_Doodad_KingsCrest_Barrel", &[0, 1, 2, 3, 4, 5], 0.4), ("Storm_Doodad_KingsCrest_Tools", &[0, 1, 2], 0.3)], 4.4, 0.4, 0.3, Zone::All),
            ], ..base
        },
    }
}
/// The same area made of another family or as another sort: its outline, its chance and what the map says of it stay.
pub fn again(old: &Area, sort: Sort, family: &Family) -> Area {
    let new = area(sort, family);
    Area { points: old.points.clone(), is_bent: old.is_bent, seed: old.seed, origin: old.origin, symmetry: old.symmetry, ..new }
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
