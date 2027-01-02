//! Base98785 0xa18aa0 effect node children. Only resolved references belong
//! here. A missing link requires Field::Missing at the caller, not None.
use super::Chain;

/// 0x686820. The player on the tagged link and the signed six bits in
/// the facing word are independent inputs. Coordinates are already decoded.
pub struct EffectLocation {
    pub tag: u32,
    pub unit_link: Option<u16>,
    pub link_player: u8,
    pub xyz: [i32; 3],
    pub packed_facing: u32,
    pub flags: u16,
    pub at_22: u8,
}

/// 0xa18aa0 following the three +170 words. Offsets refer to the node.
pub struct EffectTail<'a> {
    pub at_190: [u8; 4],
    pub links: [Option<u16>; 2],
    pub at_1a8: u32,
    pub mask: [u32; 4],
    pub at_1bc: [u32; 7],
    pub at_1d8: [u16; 3],
    pub at_1de: [u8; 2],
    pub ids: &'a [u32],
    pub at_200: [u32; 6],
    pub vectors: [[u32; 3]; 4],
    pub at_250: u32,
    pub at_258: [u16; 2],
    pub at_264: [u8; 4],
    pub at_268: [u32; 5],
    pub at_27c: [u32; 2],
}

impl Chain {
    /// 0x686820 -> 0x2019e00 (0x5ed790), 0x6869c0.
    pub(super) fn effect_location(&mut self, loc: &EffectLocation) {
        self.word(loc.tag);
        self.short(loc.unit_link.unwrap_or(u16::MAX));
        self.bytes(&[loc.link_player & 0x1f]);
        self.words(&loc.xyz.map(|v| v as u32));
        let packed = loc.packed_facing as i32;
        self.word(((packed << 6) >> 6) as u32);
        self.word((packed >> 26) as u32);
        self.short(loc.flags);
        self.bytes(&[loc.at_22]);
    }

    /// 0xa18aa0. Neither the pointer padding nor the first two words
    /// of +248 (0xbf9170 -> empty 0xb6e4d0) contribute.
    pub(super) fn effect_tail(&mut self, node: &EffectTail<'_>) {
        self.bytes(&node.at_190);
        for link in node.links {
            self.short(link.unwrap_or(u16::MAX)); // 0x5edb50, 0x5ec6b0
        }
        self.word(node.at_1a8);
        self.words(&node.mask); // 0x635120 -> 0x63f9f0
        self.words(&node.at_1bc);
        for v in node.at_1d8 {
            self.short(v);
        }
        self.bytes(&node.at_1de);
        self.count(node.ids.len()); // 0xa1b7e0
        self.words(node.ids);
        self.words(&node.at_200);
        for vector in &node.vectors {
            self.words(vector);
        }
        self.word(node.at_250);
        for v in node.at_258 {
            self.short(v);
        }
        let [a, b, c, d] = node.at_264;
        self.bytes(&[b, a, c, d]);
        self.words(&node.at_268);
        self.words(&node.at_27c); // 0xbf94f0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_checksum::{
        crc_bytes,
        subsystems::{Child, Field, Input},
    };

    /// 0x686820 sign extends each packed component, including negative players.
    #[test]
    fn crc_effect_location_signed_components() {
        let loc = EffectLocation {
            tag: 1,
            unit_link: None,
            link_player: 0xe3,
            xyz: [2, 3, 4],
            packed_facing: 0xfbff_fffd,
            flags: 0x1234,
            at_22: 5,
        };
        let mut bytes = vec![1, 0, 0, 0, 255, 255, 3];
        for value in [2i32, 3, 4, -3, -2] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0x34, 0x12, 5]);
        let mut chain = Chain(!0);
        chain.child(&Child::Location(&loc)).unwrap();
        assert_eq!(chain.0, crc_bytes(!0, &bytes));
    }

    /// 0xa1bbd0 -> 0xa18aa0 has no outer count. Only the +1e0 IDs
    /// carry one. Make the +264 byte permutation observable.
    #[test]
    fn crc_effect_node_tail_order() {
        let tail = EffectTail {
            at_190: [1, 2, 3, 4],
            links: [None, Some(0x1234)],
            at_1a8: 1,
            mask: [2, 3, 4, 5],
            at_1bc: [6, 7, 8, 9, 10, 11, 12],
            at_1d8: [13, 14, 15],
            at_1de: [16, 17],
            ids: &[18, 19],
            at_200: [20, 21, 22, 23, 24, 25],
            vectors: [[26, 27, 28], [29, 30, 31], [32, 33, 34], [35, 36, 37]],
            at_250: 38,
            at_258: [39, 40],
            at_264: [41, 42, 43, 44],
            at_268: [45, 46, 47, 48, 49],
            at_27c: [50, 51],
        };
        let rest = Child::EffectTail(&tail);
        let object = Child::Object {
            ids: [1, 2],
            sections: [Field::Bytes(&[0; 30]); 7],
            at_170: [0; 3],
            rest: Field::Child(&rest),
        };
        let mut bytes = vec![1, 0, 2, 0];
        bytes.extend([0; 7 * 30 + 12]);
        bytes.extend([1, 2, 3, 4, 255, 255, 0x34, 0x12]);
        bytes.extend((1u32..=12).flat_map(u32::to_le_bytes));
        bytes.extend([13, 0, 14, 0, 15, 0, 16, 17, 2, 0, 0, 0]);
        bytes.extend((18u32..=38).flat_map(u32::to_le_bytes));
        bytes.extend([39, 0, 40, 0, 42, 41, 43, 44]);
        bytes.extend((45u32..=51).flat_map(u32::to_le_bytes));
        assert_eq!(
            Input::Objects(&[Field::Child(&object)]).checksum(),
            Ok((0x70, !crc_bytes(!0, &bytes)))
        );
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
