//! What a unit is in the mechanics of a map: a point the sides fight for, a machine a hero gets into. The game's own script does both
//! (`TankField_Point`, `TankField_Machine` of hots-formats/arena.rs); here is only what it is told.
use crate::{place::Fixed, rules::Who};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Whose heroes stand in the circle so long, without an enemy in it, own it.
    Point { radius: Fixed, seconds: Fixed },
    Machine(Machine),
    /// A hero takes it by coming to it and brings it to an altar; so many seconds after it was given another one lies here.
    Offering { again: Fixed },
    /// The side that has brought so many of them has it: the rules go by that (`When::Taken`). `who`: whose it takes.
    Altar { needs: Fixed, radius: Fixed, who: Who },
    /// Asleep in the ice until a rule sends it along the lanes (`Deed::Flies`).
    Dragon,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Machine {
    /// Seconds from when a hero has got in; 0: until it is broken.
    pub lives: Fixed,
    /// Its health and its speed; 0: its own.
    pub life: Fixed,
    pub speed: Fixed,
    /// The model in the game's data it wears instead of its own.
    pub look: String,
    pub scale: Fixed,
    /// Nobody gets in until a rule opens it.
    pub shut: bool,
}
impl Default for Machine {
    fn default() -> Self {
        Self { lives: Fixed::of(60.0), life: Fixed(0), speed: Fixed(0), look: String::new(), scale: Fixed::of(1.0), shut: false }
    }
}
/// The circle on the ground a point is.
pub const BEACON: &str = "TownMercCampCaptureBeacon";
/// The tower that gives sight has its circle by the game's own hand.
pub const TOWER: &str = "XelNagaWatchTower";
pub const MACHINES: [(&str, &str); 3] = [("VehicleDragon", "Рыцарь-дракон"), ("VehiclePlantHorror", "Ужас Садов"), ("VolskayaVehicle", "Робот «Триглав»")];
/// The units a ground of ours brings itself (hots-formats, own_units.rs): the game's battlegrounds do not know them.
pub const OFFERING: &str = "TankFieldGift";
pub const ALTAR: &str = "TankFieldAltar";
pub const DRAGON: &str = "TankFieldDragon";
pub const ENT: [&str; 2] = ["TankFieldEntDefender", "TankFieldEntLaner"];
/// Whether a unit is there on a ground made for the map alone.
pub fn needs_own_ground(name: &str) -> bool {
    [OFFERING, ALTAR, DRAGON].contains(&name) || ENT.contains(&name)
}
/// All that a mechanic of a map is built of: the unit, its name, what it does.
pub const MECHANICS: [(&str, &str, &str); 15] = [
    (BEACON, "Точка захвата", "Чьи герои простоят в круге, тому она и принадлежит. На неё опираются правила"),
    (TOWER, "Дозорная башня", "Даёт обзор той стороне, что её держит"),
    (OFFERING, "Подношение", "Герой подбирает его, подойдя, и несёт к алтарю. Погибнет, и оно останется лежать"),
    (ALTAR, "Ледяной алтарь", "Сюда сдают подношения. Кто сдал сколько нужно, того и алтарь: на это опираются правила"),
    (DRAGON, "Синдрагоса во льду", "Спит, пока правило не разбудит. Летит по всем линиям и замораживает врагов"),
    ("VehicleDragon", "Рыцарь-дракон", "Герой садится и управляет. Открыт сразу или по правилу"),
    ("VehiclePlantHorror", "Ужас Садов", "Герой садится и управляет. Открыт сразу или по правилу"),
    ("VolskayaVehicle", "Робот «Триглав»", "Для двоих: водитель и стрелок"),
    ("ConveyorBelt3x3East", "Конвейер, вправо", "Несёт всех, кто на нём стоит. Ставьте встык"),
    ("ConveyorBelt3x3West", "Конвейер, влево", "Несёт всех, кто на нём стоит. Ставьте встык"),
    ("ConveyorBelt3x3North", "Конвейер, вверх", "Несёт всех, кто на нём стоит. Ставьте встык"),
    ("ConveyorBelt3x3South", "Конвейер, вниз", "Несёт всех, кто на нём стоит. Ставьте встык"),
    ("ConveyorBelt3x3NorthEast", "Конвейер, вправо вверх", "Несёт всех, кто на нём стоит. Ставьте встык"),
    ("ConveyorBelt3x3SouthEast", "Конвейер, вправо вниз", "Несёт всех, кто на нём стоит. Ставьте встык"),
    ("ConveyorBelt3x3SouthWest", "Конвейер, влево вниз", "Несёт всех, кто на нём стоит. Ставьте встык"),
];
/// Which way a belt carries, in degrees.
pub fn belt(name: &str) -> Option<f64> {
    Some(match name.strip_prefix("ConveyorBelt3x3")? {
        "East" => 0.0,
        "NorthEast" => 45.0,
        "North" => 90.0,
        "NorthWest" => 135.0,
        "West" => 180.0,
        "SouthWest" => 225.0,
        "South" => 270.0,
        "SouthEast" => 315.0,
        _ => return None,
    })
}
impl Role {
    /// What a unit of this name is from the beginning.
    pub fn of(name: &str) -> Option<Self> {
        match name {
            BEACON => Some(Self::Point { radius: Fixed::of(4.0), seconds: Fixed::of(5.0) }),
            OFFERING => Some(Self::Offering { again: Fixed::of(20.0) }),
            ALTAR => Some(Self::Altar { needs: Fixed::of(3.0), radius: Fixed::of(3.0), who: Who::Any }),
            DRAGON => Some(Self::Dragon),
            _ if MACHINES.iter().any(|one| one.0 == name) => Some(Self::Machine(Machine::default())),
            _ => None,
        }
    }
}
