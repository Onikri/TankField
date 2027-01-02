use super::*;
use std::cell::RefCell;

struct TestWorld {
    unit: SourceUnit,
    delay: &'static str,
    seed: CreepFootprint,
    grown: CreepFootprint,
    random: &'static [u32],
    draws: usize,
    events: Vec<CreepEvent>,
    validators: RefCell<Vec<String>>,
    validator_failure: &'static str,
}

impl TestWorld {
    /// 0xc33dd0 and 0xc34920 use the seed and resolved growth footprints.
    fn new(grown: Rect) -> Self {
        let seed = Rect {
            min: [0; 2],
            max: [1; 2],
        };
        Self {
            unit: SourceUnit {
                position: [16 << 12; 2],
                owner: 1,
                eligible: true,
                building: false,
                birth_at_loop_zero: false,
                time_step: 0x1000,
                creep_rate: 0x1000,
            },
            delay: "0",
            seed: CreepFootprint {
                bounds: seed,
                cells: seed.cells().collect(),
            },
            grown: CreepFootprint {
                bounds: grown,
                cells: grown.cells().collect(),
            },
            random: &[],
            draws: 0,
            events: Vec::new(),
            validators: RefCell::new(Vec::new()),
            validator_failure: "",
        }
    }
}

impl CreepWorld for TestWorld {
    /// 0xc34920 synthetic timing and footprint links.
    fn catalog_field(&self, _: &str, field: &str) -> Result<Option<String>, String> {
        Ok(match field {
            "Delay" => Some(self.delay),
            "Period" => Some("0.125"),
            "Start" | "Birth" => Some("seed"),
            "Grown" => Some("grown"),
            _ => None,
        }
        .map(str::to_owned))
    }

    /// 0xc352d0 validator order fixture.
    fn validator_links(&self, _: &str, field: &str) -> Result<Vec<String>, String> {
        Ok(match field {
            "RemoveValidatorArray" => vec!["remove".into(), "remove2".into()],
            "DisableValidatorArray" => vec!["disable".into()],
            _ => Vec::new(),
        })
    }

    /// 0xc33dd0 resolves the fixture footprints.
    fn footprint_cells(&self, link: &str) -> Result<Option<CreepFootprint>, String> {
        Ok(match link {
            "seed" => Some(self.seed.clone()),
            "grown" => Some(self.grown.clone()),
            _ => None,
        })
    }

    /// 0xc352d0 / 0xc34920 resolve this holder.
    fn source_unit(&self, _: u32) -> Result<SourceUnit, String> {
        Ok(self.unit)
    }

    /// 0xa25bf0 evaluation trace, including owner passthrough.
    fn validate_source(&self, link: &str, _: u32, owner: u8, _: &CreepMap) -> Result<bool, String> {
        assert_eq!(owner, self.unit.owner);
        self.validators.borrow_mut().push(link.into());
        Ok(link != self.validator_failure)
    }

    /// 0xb17a60 supplies a single game loop for the blend fixtures.
    fn global_time_step(&self) -> Result<i32, String> {
        Ok(0x1000)
    }

    /// 0xb61e60 / 0x1f1cf40. Use a fixed test word for synthetic cases.
    fn random_word(&mut self, stream: usize) -> u32 {
        assert_eq!(stream, 6);
        let value = self.random.get(self.draws).copied().unwrap_or(0);
        self.draws += 1;
        value
    }

    /// 0xc33b40 / 0xaa00c0 / 0xaa04d0 capture the event inputs for assertions.
    fn creep_event(&mut self, event: CreepEvent) {
        self.events.push(event);
    }
}

/// 0xaa0920 exercises the stock core CGame fields with fixture terrain.
fn map(terrain: &[u16]) -> CreepMap {
    CreepMap::from_terrain(
        Rect {
            min: [0; 2],
            max: [32; 2],
        },
        terrain,
        CreepGame {
            blend_time: 0x10000,
            decay_time: game_time("1.05").unwrap(),
            decay_limit: 5,
            decay_weight_multiplier: 2,
            decay_weight_bonus: 2,
            density_decay_time: 0,
            density_persistent: false,
        },
    )
    .unwrap()
}

/// 0x9708a0 -> 0xa9cc10. Cell layout starts at +0x1c.
fn raw_cell(map: &CreepMap, [x, y]: Point) -> u8 {
    map.crc_input(0x30).unwrap()[0x1c + y as usize * 256 + x as usize]
}

/// 0xc33dd0, 0xaa00c0 and 0xaa23c0. These words come from the image generator
/// initialized with w31longe stream 6 at loop 776. The trace observes the
/// cumulative stream endpoints after 41, 51 and 65 draws (777, 779 and 781).
#[test]
fn creep_growth_matches_eternal_stream_checkpoints() {
    const WORDS: &[u32] = &[
        0x43f72743, 0x2504a441, 0x0889bf99, 0xc5b2057d, 0x876ebba0, 0xc594f35f, 0x258898b0,
        0x88666fe5, 0x168b885f, 0x2393e8ba, 0x25f05a9f, 0x3e7e1902, 0x9808f254, 0x038322e8,
        0x6d498424, 0x8a5e8ef0, 0xdf54f8b8, 0xa5bfc534, 0x922427be, 0xb9b08168, 0xcee20776,
        0x956dd2f4, 0xfaaf210c, 0x0b01d152, 0x7fadcba0, 0x0b3a57f8, 0xa411f8fa, 0x64525313,
        0x23b9b32d, 0x5aa3a572, 0xdd1f6341, 0x1674c49b, 0xc38bdd3f, 0x912ee833, 0x25711ce8,
        0xf7b73447, 0xe4324346, 0x42df197b, 0x79202c58, 0x52be08b1, 0xeda73e30, 0x4279aaf1,
        0x2c4143b4, 0xe30c7d05, 0xf3cd7dc6, 0x9407c7c1, 0xca8cc9b0, 0xd43c0621, 0xe01260b7,
        0xe6768548, 0xd6da0d00, 0xb44482f2, 0x2e9dbc68, 0xda5d4588, 0xd38b7096, 0x4880871f,
        0x95773da3, 0x80b0a38a, 0x993cdab9, 0xebd316dc, 0xeaaa0c24, 0x836ae820, 0x1edef9dd,
        0xa3d412f0, 0x095382bc,
    ];
    let mut world = TestWorld::new(Rect {
        min: [-7; 2],
        max: [8; 2],
    });
    // XML Place rows, from the outside inward.
    let widths = [5, 9, 11, 13, 13, 15, 15, 15, 15, 15, 13, 13, 11, 9, 5];
    world
        .grown
        .cells
        .retain(|&[x, y]| x.abs() <= widths[(y + 7) as usize] / 2);
    world.random = WORDS;
    world.delay = "0.25";
    world.unit.time_step = 0;
    let mut map = map(&[0; 1024]);
    let catalog = SourceCatalog::load(&world, "fixture").unwrap();
    let mut source = CreepSource::attach(1, catalog, 773, &mut map, &mut world).unwrap();
    assert_eq!(
        source.crc_tail(),
        [0, 2, 0, 0x40, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0]
    );
    world.unit.time_step = 0x1000;
    let checks = [0, 0, 0, 41, 41, 51, 51, 65];
    for (offset, draws) in checks.into_iter().enumerate() {
        source
            .tick(774 + offset as u32, &mut map, &mut world)
            .unwrap();
        map.tick(&mut world).unwrap();
        assert_eq!(world.draws, draws);
    }
    assert!(map.has_cell([16, 16]).unwrap());
    assert!(map.has_cell([17, 18]).unwrap());
    assert!(!map.has_cell([18, 18]).unwrap());
}

/// 0xc352d0 / 0xc348a0 / 0xaa23c0. The overlapping count survives removal
/// of one source, then the unsupported cell is selected and loses its low nibble.
#[test]
fn creep_overlap_and_recession() {
    let mut map = map(&[0; 1024]);
    let cell = [16; 2];
    let mut world = TestWorld::new(Rect {
        min: [0; 2],
        max: [1; 2],
    });
    let catalog = SourceCatalog::load(&world, "fixture").unwrap();
    let mut first = CreepSource::attach(1, catalog.clone(), 1, &mut map, &mut world).unwrap();
    let mut second = CreepSource::attach(2, catalog, 1, &mut map, &mut world).unwrap();
    world.validators.borrow_mut().clear();
    world.validator_failure = "remove";
    first.tick(2, &mut map, &mut world).unwrap();
    assert!(first.remove_pending);
    assert_eq!(*world.validators.borrow(), ["remove"]);
    first.detach(&mut map, &mut world);
    for _ in 0..16 {
        map.tick(&mut world).unwrap();
    }
    assert_eq!(raw_cell(&map, cell) & 0x1f, 0x1f);
    second.detach(&mut map, &mut world);
    for _ in 0..512 {
        if !map.has_cell(cell).unwrap() {
            break;
        }
        map.tick(&mut world).unwrap();
    }
    assert!(!map.has_cell(cell).unwrap());
    assert!(world.events.contains(&CreepEvent::RecessionStarted(cell)));
    assert!(world.events.contains(&CreepEvent::Receded(cell)));
}

/// 0xa9d740 / 0xa9ee50 startup and the 0xa9cc10 / 0xaa2910 / 0xa40c50 layouts.
#[test]
fn creep_map_startup_crc_spans() {
    let mut terrain = [0; 1024];
    terrain[33] = 0x10;
    terrain[34] = 0x30;
    let map = map(&terrain);
    let creep = map.crc_input(0x30).unwrap();
    assert_eq!(creep.len(), 0x70480);
    assert_eq!(creep[0x1c + 1], 0x20);
    assert_eq!(creep[0x1c + 256 + 1], 0x1f);
    assert_eq!(creep[0x1c + 256 + 2], 0x80);
    assert_eq!(&creep[0x1002c + 514..0x1002c + 516], &[0, 0x80]);
    assert_eq!(map.crc_input(0x34).unwrap().len(), 0x20414);
    assert_eq!(map.crc_input(0x44).unwrap().len(), 0x20010);
    assert_eq!(map.crc_words(false), [(0x30, 0), (0x34, 0), (0x44, 0)]);
}

/// 0xaa14d0 / 0xaa1b80 overlap and 0xaa3100 / 0xaa3280 density updates.
#[test]
fn creep_footprint_writers_preserve_overlapping_blockers() {
    let mut terrain = [0; 1024];
    terrain[33] = 0x10;
    let mut map = map(&terrain);
    let cell = [1, 1];
    let footprint = &[cell];
    map.add_footprint_blockers(footprint, &[]);
    map.add_footprint_blockers(footprint, &[]);
    map.remove_footprint_blockers(footprint, &[]);
    assert_eq!(raw_cell(&map, cell), 0x90);
    map.remove_footprint_blockers(footprint, &[]);
    assert_eq!(raw_cell(&map, cell), 0x10);
    map.update_density_footprint(footprint, true, false);
    let density = map.crc_input(0x34).unwrap();
    assert_eq!(&density[..4], &[1, 0, 0, 0]);
    let entry = 0x14 + 2 * 257;
    assert_eq!(&density[entry..entry + 2], &[0, 2]);
    map.update_density_footprint(footprint, false, false);
    assert_eq!(&map.crc_input(0x34).unwrap()[entry..entry + 2], &[0, 0]);
}

/// 0x993680 / 0xc75ef0 / 0x99a660 / 0xa44010 reader branches.
#[test]
fn creep_readers_use_presence_and_stagger() {
    let mut terrain = [0; 1024];
    terrain[33] = 0x10;
    let map = map(&terrain);
    let point = [0x1000; 2];
    assert!(map.under_radius([0; 2], 0x1000).unwrap());
    assert!(mover_allows(&map, mover_requires_creep(Some(0x10)), point).unwrap());
    let location = CreepLocation {
        point,
        radius: 0,
        footprint: None,
    };
    assert!(!validate_location(
        &map,
        Some(location),
        true,
        None,
        false,
        0,
        |_| unreachable!()
    )
    .unwrap());

    let regen = CreepRegen {
        base: 4096,
        creep: 512,
        accumulator: 0,
        multiplier: 4096,
        blocked: false,
    };
    let mut unit = OnCreep {
        tag: 1 << 22,
        position: point,
        radius: 0,
        type_allows_creep: true,
        flags_40: 0,
        attack_multiplier: 4096 + 512,
        regen: [regen; 3],
    };
    assert_eq!(
        update_on_creep(&map, 0, false, Some(&mut unit)).unwrap(),
        OnCreepChanges::default()
    );
    let changes = update_on_creep(&map, 1, false, Some(&mut unit)).unwrap();
    assert_eq!(unit.flags_40, 8);
    assert_eq!(changes.attack_factor, Some(4608));
    assert_eq!(
        changes.regen_notifications,
        [Some((3, 512)), Some((7, 512)), Some((11, 512))]
    );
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
