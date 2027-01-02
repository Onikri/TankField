//! The rule for gates and walls against the game's own data, where it has been taken out of the installation (.codex-local, not in the project).
use hots_map_project::{Angle, At, Kind, Kinds, Symmetry};
use std::{collections::HashMap, path::Path};

fn data() -> Option<Vec<Kind>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.codex-local/install-98785-xml/mods/heroesdata.stormmod/base.stormdata/gamedata");
    let text = |name: &str| std::fs::read_to_string(folder.join(name)).ok();
    let (units, grounds) = (text("unitdata.xml")?, text("footprintdata.xml")?);
    let (units, grounds) = (roxmltree::Document::parse(&units).unwrap(), roxmltree::Document::parse(&grounds).unwrap());
    let ground: HashMap<&str, ([i32; 4], Vec<String>)> = grounds.root_element().children().filter_map(|g| {
        let layer = g.children().find(|l| l.has_tag_name("Layers") && l.attribute("index") == Some("Place"))?;
        let area: Vec<i32> = layer.attribute("Area")?.split(',').map(|x| x.parse().unwrap()).collect();
        let rows = layer.children().filter(|r| r.has_tag_name("Rows")).filter_map(|r| r.attribute("value").map(str::to_owned));
        Some((g.attribute("id")?, (area.try_into().unwrap(), rows.collect())))
    }).collect();
    Some(units.root_element().children().filter(|u| u.has_tag_name("CUnit") && u.attribute("default").is_none()).filter_map(|u| {
        let field = |name: &str| u.children().find(|f| f.has_tag_name(name)).and_then(|f| f.attribute("value"));
        let ground = field("Footprint").and_then(|f| ground.get(f));
        Some(Kind::new(u.attribute("id")?, field("Facing").map_or(0.0, |f| f.parse().unwrap()), ground.map(|g| g.0), ground.map_or(&[], |g| &g.1)))
    }).collect())
}
fn shape(ground: impl Iterator<Item = [i32; 2]>) -> Vec<[i32; 2]> {
    let mut all: Vec<_> = ground.collect();
    let least = [0, 1].map(|k| all.iter().map(|c| c[k]).min().unwrap());
    all.iter_mut().for_each(|c| *c = [c[0] - least[0], c[1] - least[1]]);
    all.sort();
    all
}

#[test]
fn a_brother_lies_as_the_mirrored_one_would() {
    let Some(data) = data() else { return println!("the data is not here: nothing is tested") };
    let kinds = Kinds::new(data.clone());
    let mut met = HashMap::<bool, usize>::new();
    for kind in data.iter().filter(|k| k.name.starts_with("TownGateL2") && !k.name.contains("L215") || k.name.starts_with("TownWallRadial")) {
        for by in Symmetry::ALL {
            let (name, facing) = if by == Symmetry::Turn { kinds.turned(&kind.name, kind.facing, Angle::of(180.0)) } else { kinds.mirrored(&kind.name, kind.facing, by) };
            let brother = kinds.get(&name).unwrap();
            assert_eq!(brother.facing, facing);
            let mirror = |[x, y]: [i32; 2]| match by {
                Symmetry::None => [x, y],
                Symmetry::Turn => [-x, -y],
                Symmetry::LeftRight => [-x, y],
                Symmetry::UpDown => [x, -y],
                Symmetry::Rising => [y, x],
                Symmetry::Falling => [-y, -x],
            };
            let same = shape(brother.ground.iter().copied()) == shape(kind.ground.iter().map(|c| mirror(*c)));
            assert!(same, "{} by {by:?} became {name}", kind.name);
            *met.entry(name == kind.name).or_default() += 1;
        }
    }
    assert_eq!(met.values().sum::<usize>(), (12 + 72) * 6, "all of them were looked at");
}
#[test]
fn a_wall_goes_round_in_24_steps() {
    let Some(data) = data() else { return };
    let kinds = Kinds::new(data);
    let start = kinds.get("TownWallRadial0L3").unwrap().facing;
    let (mut name, mut facing) = ("TownWallRadial0L3".to_owned(), start);
    let mut seen = Vec::new();
    for _ in 0..24 {
        (name, facing) = kinds.turned(&name, facing, Angle::of(15.0));
        assert!(!seen.contains(&name));
        seen.push(name.clone());
    }
    assert_eq!(name, "TownWallRadial0L3");
    let turned = |name: &str, by: f64| kinds.turned(name, kinds.get(name).unwrap().facing, Angle::of(by)).0;
    assert_eq!(turned("TownGateL3Horizontal", 180.0), "TownGateL3Horizontal");
    assert_eq!(turned("TownGateL3HorizontalTopVisionBlocked", 90.0), "TownGateL3VerticalLeftVisionBlocked");
    let step = |names: &[&str]| kinds.step(names.iter().copied(), Angle::of(15.0));
    assert_eq!((step(&["TownWallRadial0L3"]), step(&["TownWallRadial0L3", "TownGateL3BLUR"]), step(&["KingsCore"])), (Angle::of(15.0), Angle::of(45.0), Angle::of(15.0)));
}
/// What the engine of 98785 made of `unit KIND 11 X Y` with the match standing still (.codex-local/port/try/me2.txt): the place and the facing.
#[test]
fn a_new_one_stands_as_the_engine_puts_it() {
    let Some(data) = data() else { return };
    let kinds = Kinds::new(data);
    let all = [
        ("TownGateL2Horizontal", [50.0, 82.0], [50.0, 82.0], -90.0), ("TownGateL2BLUR", [57.0, 82.0], [57.0, 82.0], -45.0),
        ("TownGateL2Vertical", [64.0, 82.0], [64.0, 82.0], 0.0), ("TownGateL2BRUL", [71.0, 82.0], [71.0, 82.0], 45.0),
        ("TownWallRadial0L2", [48.0, 67.0], [48.0, 67.5], -15.007324), ("TownWallRadial4L2", [53.0, 67.0], [53.5, 67.0], -75.00366),
        ("TownWallRadial8L2", [58.0, 67.0], [58.5, 67.5], -135.0), ("TownWallRadial12L2", [63.0, 67.0], [63.0, 67.5], 164.99268),
        ("TownWallRadial16L2", [68.0, 67.0], [68.5, 67.0], 104.99634), ("TownWallRadial20L2", [73.0, 67.0], [73.5, 67.5], 45.0),
        ("TownTownHallL2", [78.0, 82.0], [78.5, 82.5], -135.0),
    ];
    for (name, [x, y], [there_x, there_y], facing) in all {
        assert_eq!(kinds.seat(name, At::of(x, y)), At::of(there_x, there_y), "{name}");
        let off = (kinds.get(name).unwrap().facing.degrees() - facing + 180.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 0.011, "{name} off by {off}"); // the engine keeps a unit's facing in 32768 parts of a turn
    }
}
#[test]
fn a_belt_that_is_turned_carries_another_way() {
    let kinds = Kinds::new([]);
    let turned = |name: &str, by: f64| kinds.turned(name, kinds.get(name).unwrap().facing, Angle::of(by));
    assert_eq!(turned("ConveyorBelt3x3East", 90.0), ("ConveyorBelt3x3North".to_owned(), Angle::of(90.0)));
    assert_eq!(turned("ConveyorBelt3x3South", 90.0).0, "ConveyorBelt3x3East");
    assert_eq!(turned("ConveyorBelt3x3NorthEast", 180.0).0, "ConveyorBelt3x3SouthWest");
    assert_eq!(kinds.mirrored("ConveyorBelt3x3East", Angle::of(0.0), Symmetry::LeftRight).0, "ConveyorBelt3x3West");
    assert_eq!(kinds.mirrored("ConveyorBelt3x3East", Angle::of(0.0), Symmetry::Turn).0, "ConveyorBelt3x3West");
    assert_eq!(kinds.step(["ConveyorBelt3x3East"].into_iter(), Angle::of(15.0)), Angle::of(90.0));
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
