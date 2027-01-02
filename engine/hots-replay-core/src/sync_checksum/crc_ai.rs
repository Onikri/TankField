//! Base98785 0x1ce2bd0. Collections must be in native traversal order.
//! None means a known null pointer. Use Field::Missing for unavailable state.
use super::{Chain, Field, Result};

/// 0x1d34840, including its 0x1d35610 array.
pub struct Group<'a> {
    pub entries: &'a [(u8, [u32; 10])],
    pub at_18: [u32; 6],
}

/// 0x1d34a30. The second array contains 0x1d354e0 records.
pub struct Side<'a> {
    pub groups: &'a [Group<'a>],
    pub entries: &'a [(u8, u16, [u32; 7])],
    pub at_30: [u32; 6],
    pub flags: [u8; 3],
}

/// 0x1d352f0. Waypoints are 0x1d35770 records.
pub struct Lane<'a> {
    pub waypoints: &'a [[u32; 4]],
    pub at_18: [u32; 2],
    pub sides: [Side<'a>; 2],
}

/// 0x1d3eaa0.
pub struct Goal {
    pub words: [u32; 10],
    pub links: [Option<u16>; 2],
}

/// 0x1d33e80.
#[derive(Clone, Copy)]
pub struct Player {
    pub flag: u8,
    pub at_04: [u32; 5],
    pub links: [(Option<u16>, u32); 2],
}

/// 0x1ce2bd0. Each team requires its own 0x1d422e0 -> 0x1d406c0 payload.
pub struct State<'a> {
    pub header: [u32; 2],
    pub lanes: &'a [Lane<'a>],
    pub ordered_nodes: &'a [([u32; 3], u16, u8)],
    pub at_48: [u32; 2],
    pub goals: Option<&'a [(&'a [Goal], u8)]>,
    pub teams: &'a [Field<'a>],
    pub ids: [&'a [u32]; 2],
    pub at_b0: u32,
    pub players: &'a [Player; 16],
    pub at_b60: &'a [[u32; 8]],
    pub flags: [u8; 2],
}

impl Chain {
    /// 0x1d352f0 -> 0x1d35770 and twice 0x1d34a30.
    fn ai_lane(&mut self, lane: &Lane<'_>) {
        self.count(lane.waypoints.len());
        for point in lane.waypoints {
            self.words(point);
        }
        self.words(&lane.at_18);
        for side in &lane.sides {
            self.count(side.groups.len());
            for group in side.groups {
                self.count(group.entries.len());
                for (flag, words) in group.entries {
                    self.bytes(&[*flag]);
                    self.words(words);
                }
                self.words(&group.at_18);
            }
            self.count(side.entries.len());
            for (flag, short, words) in side.entries {
                self.bytes(&[*flag]);
                self.short(*short);
                self.words(words);
            }
            self.words(&side.at_30);
            self.bytes(&side.flags);
        }
    }

    /// 0x1ce2bd0 -> 0x1d35450 -> 0x1d345e0, then goals, teams and players.
    pub(super) fn ai_state(&mut self, state: &State<'_>) -> Result<()> {
        self.words(&state.header);
        self.count(state.lanes.len());
        for lane in state.lanes {
            self.ai_lane(lane);
        }
        self.count(state.ordered_nodes.len());
        for (words, short, flag) in state.ordered_nodes {
            self.words(words); // tree key then 0x1d35200
            self.short(*short);
            self.bytes(&[*flag]);
        }
        self.words(&state.at_48);
        if let Some(groups) = state.goals {
            // 0x1d3e930 omits even the count for null
            self.count(groups.len());
            for &(goals, flag) in groups {
                self.count(goals.len());
                for goal in goals {
                    self.words(&goal.words);
                    for link in goal.links {
                        self.short(link.unwrap_or(u16::MAX));
                    }
                }
                self.bytes(&[flag]);
            }
        }
        self.count(state.teams.len());
        self.records(state.teams)?;
        for ids in state.ids {
            // 0xa1b7e0
            self.count(ids.len());
            self.words(ids);
        }
        self.word(state.at_b0);
        for player in state.players {
            // 0x1d33e80 -> 0x1d6f340 and 0x5ec1d0
            self.bytes(&[player.flag]);
            self.words(&player.at_04);
            for (link, value) in player.links {
                self.short(link.unwrap_or(u16::MAX));
                self.word(value);
            }
        }
        self.count(state.at_b60.len()); // 0x1d338a0 -> 0x1d33740
        for row in state.at_b60 {
            self.words(row);
        }
        self.bytes(&state.flags);
        Ok(())
    }
}

/// 0x1ce2bd0 checks the absence of padding and propagation of a missing team.
#[test]
fn crc_ai_state_order() {
    use super::{crc_bytes, Child, Missing};
    let players = [Player {
        flag: 1,
        at_04: [0; 5],
        links: [(None, 2), (Some(3), 4)],
    }; 16];
    let mut state = State {
        header: [0; 2],
        lanes: &[],
        ordered_nodes: &[],
        at_48: [0; 2],
        goals: Some(&[(&[], 5)]),
        teams: &[Field::Missing(0x1d406c0)],
        ids: [&[9], &[]],
        at_b0: 10,
        players: &players,
        at_b60: &[],
        flags: [11, 12],
    };
    assert_eq!(
        Chain(!0).child(&Child::AiState(&state)),
        Err(Missing(0x1d406c0))
    );
    state.teams = &[Field::Byte(6)];
    let mut bytes = vec![0; 24];
    bytes.extend([1, 0, 0, 0, 0, 0, 0, 0, 5, 1, 0, 0, 0, 6]);
    bytes.extend([1, 9, 0, 10].into_iter().flat_map(u32::to_le_bytes));
    for _ in 0..16 {
        bytes.push(1);
        bytes.extend([0; 20]);
        bytes.extend([255, 255, 2, 0, 0, 0, 3, 0, 4, 0, 0, 0]);
    }
    bytes.extend([0, 0, 0, 0, 11, 12]);
    let mut c = Chain(!0);
    c.child(&Child::AiState(&state)).unwrap();
    assert_eq!(c.0, crc_bytes(!0, &bytes));
}

/// 0x1d352f0 places both variable-length sides after the waypoints.
#[test]
fn crc_ai_lane_order() {
    use super::crc_bytes;
    let lane = Lane {
        waypoints: &[[1, 2, 3, 4]],
        at_18: [5, 6],
        sides: [
            Side {
                groups: &[Group {
                    entries: &[(7, [0; 10])],
                    at_18: [0; 6],
                }],
                entries: &[(8, 0x1234, [0; 7])],
                at_30: [0; 6],
                flags: [9, 10, 11],
            },
            Side {
                groups: &[],
                entries: &[],
                at_30: [0; 6],
                flags: [12, 13, 14],
            },
        ],
    };
    let mut bytes: Vec<_> = [1, 1, 2, 3, 4, 5, 6, 1, 1]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    bytes.push(7);
    bytes.extend([0; 64]);
    bytes.extend([1, 0, 0, 0, 8, 0x34, 0x12]);
    bytes.extend([0; 52]);
    bytes.extend([9, 10, 11]);
    bytes.extend([0; 32]);
    bytes.extend([12, 13, 14]);
    let mut c = Chain(!0);
    c.ai_lane(&lane);
    assert_eq!(c.0, crc_bytes(!0, &bytes));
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
