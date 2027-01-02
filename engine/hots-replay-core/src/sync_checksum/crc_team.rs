//! Base98785 0x1d422e0 -> 0x1d406c0. One team in ai::State::teams.
use super::Chain;

/// Both 0x1d40bd0 arrays contain decoded coordinates in words 1 and 2.
/// Entries of the first array have an additional word at +28.
pub struct AiTeam<'a> {
    pub flags: [u8; 4],
    pub at_04: u32,
    pub at_08: &'a [[u32; 11]],
    pub at_20: &'a [[u32; 10]],
    pub at_38: (u32, u8),
    pub at_40: u32,
    pub at_50: [u32; 3],
    pub at_60: &'a [[u32; 3]],
    pub at_78: u32,
    pub at_98: [u32; 5],
    pub at_b0: &'a [([u32; 2], [u8; 2])],
    pub at_c8: &'a [[u32; 4]],
    pub at_e0: &'a [u32],
    pub at_f8: &'a [[u32; 2]],
}

impl Chain {
    /// 0x1d406c0. Replay flag zero stops 0x1d3bd50 after its byte.
    /// 0x1d6f5b0 (+48) is empty. 0x1d738a0 ends with +78.
    pub(super) fn team(&mut self, team: &AiTeam<'_>) {
        self.bytes(&team.flags);
        self.word(team.at_04);
        self.count(team.at_08.len());
        for row in team.at_08 {
            self.words(row);
        }
        self.count(team.at_20.len());
        for row in team.at_20 {
            self.words(row);
        }
        self.word(team.at_38.0);
        self.bytes(&[team.at_38.1]);
        self.word(team.at_40);
        self.words(&team.at_50);
        self.count(team.at_60.len());
        for row in team.at_60 {
            self.words(row);
        }
        self.word(team.at_78);
        self.words(&team.at_98); // 0x1d403b0 -> 0x1d6f340
        self.count(team.at_b0.len());
        for (pair, flags) in team.at_b0 {
            // 0x1d422f0
            self.words(pair);
            self.bytes(flags);
        }
        self.count(team.at_c8.len());
        for row in team.at_c8 {
            self.words(row);
        } // 0x1d423d0
        self.count(team.at_e0.len());
        self.words(team.at_e0);
        self.count(team.at_f8.len());
        for row in team.at_f8 {
            self.words(row);
        }
    }
}

/// 0x1d406c0 omits padding after +38's child and each 0x1d422f0 flag pair.
#[test]
fn crc_team_replay_layout() {
    let team = AiTeam {
        flags: [1, 2, 3, 4],
        at_04: 5,
        at_08: &[[6; 11]],
        at_20: &[[7; 10]],
        at_38: (8, 9),
        at_40: 10,
        at_50: [11, 12, 13],
        at_60: &[[14, 15, 16]],
        at_78: 17,
        at_98: [18, 19, 20, 21, 22],
        at_b0: &[([23, 24], [25, 26])],
        at_c8: &[[27, 28, 29, 30]],
        at_e0: &[31],
        at_f8: &[[32, 33]],
    };
    let mut c = Chain(!0);
    c.field(super::Field::AiTeam(&team)).unwrap();
    let mut expected = super::crc_words(!0, &[0x04030201, 5, 1]);
    expected = super::crc_words(expected, &[6; 11]);
    expected = super::crc_words(expected, &[1]);
    expected = super::crc_words(expected, &[7; 10]);
    expected = super::crc_bytes(expected, &[8, 0, 0, 0, 9]);
    expected = super::crc_words(
        expected,
        &[
            10, 11, 12, 13, 1, 14, 15, 16, 17, 18, 19, 20, 21, 22, 1, 23, 24,
        ],
    );
    expected = super::crc_bytes(expected, &[25, 26]);
    assert_eq!(
        c.0,
        super::crc_words(expected, &[1, 27, 28, 29, 30, 1, 31, 1, 32, 33])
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
