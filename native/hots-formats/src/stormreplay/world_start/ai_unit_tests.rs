use super::{bank, schedule, Instance, Layout};
use crate::stormreplay::world_start::ai_tree::{Tree, TreeNode};

fn node(kind: &str, children: Vec<u64>, vars: &[(&str, &str)]) -> TreeNode {
    TreeNode {
        kind: kind.into(),
        children,
        attributes: vars
            .iter()
            .map(|(name, kind)| {
                (
                    "variable".into(),
                    [("name".into(), (*name).into()), ("type".into(), (*kind).into())].into(),
                )
            })
            .collect(),
    }
}

/// `0x1cf11e0`: over a full 15-tick LCM cycle for mixed periods `3` and `5` alongside period `0`,
/// each instance of period `p` runs whenever its per-period ordinal lies in
/// `[ceil(c * n / p), ((c + 1) * n - 1) / p]`, counters wrap to `0` at `p`, and period `0` never runs.
#[test]
fn scheduler_mixed_periods_and_period_zero_over_full_cycle() {
    // 4 instances of period 3, 2 instances of period 5, and 2 instances of period 0.
    let periods = [3, 0, 5, 3, 3, 0, 5, 3];
    let mut counters = [0u32; 17];
    let mut hits = vec![0u32; periods.len()];

    // Expected per-tick windows for p=3 (n=4):
    // c=0: [0, 1], c=1: [2, 2], c=2: [3, 3]
    // Expected per-tick windows for p=5 (n=2):
    // c=0: [0, 0], c=1: [1, 0] (empty!), c=2: [1, 1], c=3: [2, 1] (empty!), c=4: [2, 1] (empty!)
    let expected_tick0 = [true, false, true, true, false, false, false, false];
    let expected_tick1 = [false, false, false, false, true, false, false, false];
    let expected_tick2 = [false, false, false, false, false, false, true, true];
    let expected_tick3 = [true, false, false, true, false, false, false, false];

    for tick in 0..15 {
        let on = schedule(&mut counters, &periods);
        match tick {
            0 => assert_eq!(on, expected_tick0),
            1 => assert_eq!(on, expected_tick1),
            2 => assert_eq!(on, expected_tick2),
            3 => assert_eq!(on, expected_tick3),
            _ => {}
        }
        for (i, flag) in on.into_iter().enumerate() {
            hits[i] += u32::from(flag);
        }
    }

    // Over 15 ticks: period 3 ran 5 full cycles (5 hits each), period 5 ran 3 full cycles (3 hits each),
    // and period 0 never ran (0 hits). Counters wrapped back to 0.
    assert_eq!(hits, vec![5, 0, 3, 5, 5, 0, 3, 5]);
    assert_eq!(counters[3], 0);
    assert_eq!(counters[5], 0);
    assert_eq!(counters[0], 0);
}

/// `0x1cef9f0`: when a multi-child composite holds a negative child index (`0xff` = `-1i8`), `bank`
/// hashes the composite's index byte and that node's declared variables, then stops without following
/// any child.
#[test]
fn bank_stops_at_negative_composite_index() {
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(1, node("Select", vec![2, 3], &[("Flag", "Boolean")]));
    tree.nodes.insert(2, node("And", vec![4, 5], &[("Val", "Integer")]));
    tree.nodes.insert(3, node("MoveToPoint", vec![], &[]));
    tree.nodes.insert(4, node("MoveToPoint", vec![], &[]));
    tree.nodes.insert(5, node("MoveToPoint", vec![], &[]));

    let layout = Layout::new(&tree).unwrap();
    // Root Select: byte 0 = index, byte 1 = Boolean "Flag" -> end 2 -> child And aligned to 1 at 2:
    // byte 2 = index, bytes 4..8 = Integer "Val" -> capacity 8.
    assert_eq!(layout.capacity(), 8);

    // Root index = 0xff (-1): hashes root's index (0xff) and Flag (0x01), stops before child 2.
    let instance_root_neg = Instance { locals: vec![0xff, 0x01, 0x00, 0xaa, 0x11, 0x22, 0x33, 0x44], running: 8 };
    assert_eq!(bank(&tree, &layout, &instance_root_neg), Some(vec![0xff, 0x01]));

    // Root index = 0 -> enters child 2 (And), whose index is 0xfe (-2): hashes [0x00, 0x01, 0xfe, 0x11..0x44].
    let instance_child_neg = Instance { locals: vec![0x00, 0x01, 0xfe, 0xaa, 0x11, 0x22, 0x33, 0x44], running: 8 };
    assert_eq!(
        bank(&tree, &layout, &instance_child_neg),
        Some(vec![0x00, 0x01, 0xfe, 0x11, 0x22, 0x33, 0x44])
    );
}

/// `Layout` (`ai_unit.rs:86-127`, `0x1cef9f0`): after a 1-byte composite block, a `Boolean` variable takes
/// 1 byte at alignment 1, a `Point` variable aligns to 4 bytes (width 8), and `bank` skips the alignment
/// padding between them.
#[test]
fn layout_aligns_boolean_and_point_after_composite_and_bank_skips_padding() {
    let mut tree = Tree { root: Some(1), ..Default::default() };
    tree.nodes.insert(
        1,
        node("And", vec![2], &[("B1", "Boolean"), ("P1", "Point"), ("B2", "Boolean"), ("P2", "Point")]),
    );
    tree.nodes.insert(2, node("Or", vec![3, 4], &[("P3", "Point")]));
    tree.nodes.insert(3, node("MoveToPoint", vec![], &[]));
    tree.nodes.insert(4, node("MoveToPoint", vec![], &[]));

    let layout = Layout::new(&tree).unwrap();
    // Node 1: composite byte @ 0, B1 @ 1..2, pad [2..4], P1 @ 4..12, B2 @ 12..13, pad [13..16], P2 @ 16..24.
    // Node 2: composite byte @ 24, pad [25..28], P3 @ 28..36.
    assert_eq!(layout.capacity(), 36);

    let mut locals = vec![0xaa; 36]; // poison padding bytes with 0xaa
    locals[0] = 0; // And index (single child -> follows child 2 anyway)
    locals[1] = 1; // B1
    locals[4..12].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // P1
    locals[12] = 0; // B2
    locals[16..24].copy_from_slice(&[9, 10, 11, 12, 13, 14, 15, 16]); // P2
    locals[24] = 1; // Or selects child 1 (node 4)
    locals[28..36].copy_from_slice(&[17, 18, 19, 20, 21, 22, 23, 24]); // P3

    let instance = Instance { locals, running: 36 };
    let mut expected = vec![0, 1];
    expected.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    expected.push(0);
    expected.extend_from_slice(&[9, 10, 11, 12, 13, 14, 15, 16]);
    expected.push(1);
    expected.extend_from_slice(&[17, 18, 19, 20, 21, 22, 23, 24]);
    assert_eq!(bank(&tree, &layout, &instance), Some(expected));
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
