use super::super::galaxy_world::ReplayNativeWorld;
use super::super::UnitCatalogVitals;
use super::*;
use crate::stormmap::CatalogNode;
use hots_replay_core::{
    galaxy_compile::Abi,
    galaxy_runtime::{NativeWorld, Object, Objects},
    random::{seeded_streams, RandomTable, TABLE_LEN},
};
use std::sync::Arc;

fn test_table() -> RandomTable {
    let mut words = [0u32; TABLE_LEN];
    for (i, w) in words.iter_mut().enumerate() {
        *w = (i as u32).wrapping_mul(0x9e37_79b9).wrapping_add(0x1234_5678);
    }
    RandomTable::from_words(words)
}

fn node(path: &str, attrs: &[(&str, &str)]) -> CatalogNode {
    CatalogNode {
        path: Arc::from(path),
        parent: if path.is_empty() { None } else { Some(0) },
        attributes: attrs.iter().map(|&(k, v)| (Arc::from(k), Arc::from(v))).collect(),
    }
}

fn rec(class: &str, id: &str, fields: &[(&str, &str)]) -> CatalogRecord {
    let mut nodes = vec![node("", &[])];
    nodes.extend(fields.iter().map(|&(path, value)| node(path, &[("value", value)])));
    CatalogRecord {
        class: Arc::from(class),
        id: Arc::from(id),
        parent: None,
        unit_name: None,
        fields: Arc::from([]),
        actions: Arc::from([]),
        nodes: Arc::from(nodes),
    }
}

/// `CValidatorPlayerTalent` (`0xb512d0` -> `0xc79b00` -> `0xc7ab70`):
/// - empty or invalid `Value` (`+0x100`, `0x5f1d50`) returns success (`true`);
/// - valid `Value` returns `has_talent(player, link) == (Find != 0)`, using `learned_talents` set by
///   `PlayerAddTalent` (`0x9db640`);
/// - `WhichPlayer` resolving to `None` (`owner > 15`) returns `false` (`ResultNoPlayer`, `0xc79b00`);
/// - non-`Unknown` `OtherPlayer` fails closed (`0xc7ad30`).
#[test]
fn player_talent_validator_matches_0xc7ab70() {
    let layer: Arc<[CatalogRecord]> = vec![
        rec("CTalent", "KnownTalent", &[]),
        rec("CValidatorPlayerTalent", "__default__:CValidatorPlayerTalent", &[("OtherPlayer", "Unknown")]),
        rec("CValidatorPlayerTalent", "EmptyFind0", &[("Value", ""), ("Find", "0")]),
        rec("CValidatorPlayerTalent", "EmptyFind1", &[("Value", ""), ("Find", "1")]),
        rec("CValidatorPlayerTalent", "InvalidLink", &[("Value", "NoSuchTalent"), ("Find", "1")]),
        rec("CValidatorPlayerTalent", "HasKnownCaster", &[
            ("Value", "KnownTalent"),
            ("Find", "1"),
            ("WhichPlayer", "Caster"),
        ]),
        rec("CValidatorPlayerTalent", "MissingKnownCaster", &[
            ("Value", "KnownTalent"),
            ("Find", "0"),
            ("WhichPlayer", "Caster"),
        ]),
        rec("CValidatorPlayerTalent", "HasKnownTarget", &[
            ("Value", "KnownTalent"),
            ("Find", "1"),
            ("WhichPlayer", "Target"),
        ]),
        rec("CValidatorPlayerTalent", "WithOtherPlayer", &[
            ("Value", "KnownTalent"),
            ("Find", "1"),
            ("OtherPlayer", "Target"),
        ]),
    ]
    .into();

    let table = test_table();
    let mut startup = super::super::StartupWorld::empty_for_test();
    startup.script_catalog = ScriptCatalog::new(&[layer]);
    let abi = Abi::default();
    let mut world = ReplayNativeWorld::new(&startup, &table, &abi).unwrap();
    let mut objects = Objects::default();

    let p1_unit = 1u32;
    let p2_unit = 2u32;
    let no_player_unit = 3u32;

    let validate = |id: &str, caster: u32, target: u32, world: &ReplayNativeWorld<'_>, objects: &Objects| {
        let mut streams = seeded_streams(1);
        let mut units = UnitPool::new();
        let u1 = units
            .allocate(Unit::new("Hero".into(), 1, [0, 0], 0, UnitCatalogVitals::default(), (0, 0)))
            .unwrap();
        let u2 = units
            .allocate(Unit::new("Hero".into(), 2, [0, 0], 0, UnitCatalogVitals::default(), (0, 0)))
            .unwrap();
        // UnitPool::owners only spans slots 0..16, so allocate neutral (0) and set owner = 16 afterward.
        let u_none = units
            .allocate(Unit::new("Hero".into(), 0, [0, 0], 0, UnitCatalogVitals::default(), (0, 0)))
            .unwrap();
        units.get_mut(u_none).unwrap().owner = 16;
        let map_tag = |t: u32| {
            if t == p1_unit {
                u1
            } else if t == p2_unit {
                u2
            } else {
                u_none
            }
        };
        let mut persistents = PersistentPool::default();
        let host = Effects {
            catalog: &startup.script_catalog,
            table: &table,
            streams: &mut streams,
            units: &mut units,
            objects,
            view: world.view(),
            guard: EffectGuard::default(),
            error: None,
            nodes: Default::default(),
            node_points: Default::default(),
            node_lengths: Default::default(),
            token_queues: Vec::new(),
            persistents: &mut persistents,
            persistents_start_loop: 1,
        };
        let ctx = Context { caster: map_tag(caster), source: map_tag(caster), target: map_tag(target), node: 0 };
        host.validate(id, ctx, &mut BTreeSet::new())
    };

    // Empty and invalid talent links always succeed (0xc7ab70).
    assert_eq!(validate("EmptyFind0", p1_unit, p2_unit, &world, &objects).unwrap(), true);
    assert_eq!(validate("EmptyFind1", p1_unit, p2_unit, &world, &objects).unwrap(), true);
    assert_eq!(validate("InvalidLink", p1_unit, p2_unit, &world, &objects).unwrap(), true);

    // Before learning "KnownTalent", player 1 has false for Find=1 and true for Find=0.
    assert_eq!(validate("HasKnownCaster", p1_unit, p2_unit, &world, &objects).unwrap(), false);
    assert_eq!(validate("MissingKnownCaster", p1_unit, p2_unit, &world, &objects).unwrap(), true);

    // WhichPlayer resolving to player > 15 returns false (ResultNoPlayer, 0xc79b00).
    assert_eq!(validate("HasKnownTarget", p1_unit, no_player_unit, &world, &objects).unwrap(), false);

    // OtherPlayer != Unknown fails closed (0xc7ad30).
    assert!(validate("WithOtherPlayer", p1_unit, p2_unit, &world, &objects)
        .unwrap_err()
        .contains("OtherPlayer"));

    // Learn "KnownTalent" for player 1 via PlayerAddTalent (0x9db640) and re-check both players.
    let talent_str = objects.create(Object::String("KnownTalent".into())).unwrap();
    world.invoke(0, "PlayerAddTalent", &[1, talent_str], &mut objects).unwrap();
    assert_eq!(validate("HasKnownCaster", p1_unit, p2_unit, &world, &objects).unwrap(), true);
    assert_eq!(validate("MissingKnownCaster", p1_unit, p2_unit, &world, &objects).unwrap(), false);
    assert_eq!(validate("HasKnownTarget", p1_unit, p2_unit, &world, &objects).unwrap(), false);
    assert_eq!(validate("HasKnownTarget", p2_unit, p1_unit, &world, &objects).unwrap(), true);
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
