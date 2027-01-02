//! The query layers of the navigation manager (Base98785): the layer slots `[0x33aae68] + 8 + slot * 0x70`, how a
//! unit describes its layer (`0xa84f50`), how a slot is taken (`0xa780f0`) and how the layer object is built
//! (`0xa7aaa0` with `0xa840d0`). [wave 9, 2026-12-08]
//!
//! The manager memory comes from `0x136f010` -> `0x2800f0` with the flags `0x10001`; bit 0 makes `0x27fcd1` clear
//! it (`0x1a28750`, memset 0). The constructor `0xa73780` then sets the counter `+0` to 1, the slot counter `+2` to 0
//! and gives the 8 layer objects (`+0x10 + e * 0x70`) their defaults: `+0` = 0, `+4..+0x14` = the 16 bytes at
//! `0x2f71428`, `+0x14..+0x3a` = the 0x26 bytes at `0x26b1458`, `+0x40..+0x64` = 0, `+0x64` = 0. The id dwords
//! (`+8 + e * 0x70`) keep the zeros of the allocation. Every rip reference to `0x2f71428` / `0x2f71414` is a read
//! (`0xa7379b`, `0xa7aac3`, `0xa6a860`, `0xa6e3f0`, `0xa73932`, `0xa73b65`), so the image bytes are the values.
//!
//! A layer id is `slot | (generation + 1) << 16 | counter << 24` (`0xa780f0`): the generation is byte 2 of the
//! slot's previous id, the counter the low byte of the manager `+0`. The recorded calls of `replay_join` (loops
//! 68..73, `navq/p.hsim.planner.jsonl`) follow this from a zeroed table: the k-th call of the game gets slot `k % 7`
//! and generation `k / 7 + 1`.
//!
//! Not modeled: the special layer `+0x390` (used when an id equals `[manager + 0x388]`; [`LayerTable::get`] refuses
//! that id) and the value `+0x40` (a pointer from the list `+0x48c28`, which no Rust query reads; it stays 0).

use crate::navmesh_query::{NavLayer, LAYER_SIZE};

/// `0x2f71428`: the 16 default bytes of the step matrix (`+4`).
pub const DEFAULT_STEPS: [u8; 16] = [2, 1, 2, 2, 0, 1, 0, 0, 0, 1, 2, 0, 0, 1, 0, 2];
/// `0x26b1458..0x26b147e`: the 0x26 default bytes of the region classes (`+0x14..+0x3a`).
pub const DEFAULT_CLASSES: [u8; 0x26] = [
    0, 1, 2, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1,
];
/// `0x2f71414`: the four bytes `0xa73b40` gives a new description at `+0x34`.
pub const DEFAULT_DESC_BOOLS: [u8; 4] = [1, 0, 1, 1];
/// `0xa840d0`: the byte tables by movement kind (`0x26b13e0` other kinds, `0x26b1408` kind 2, `0x26b1430` kind 3).
const KIND_OTHER: [u8; 0x28] = kind_table([2, 0, 2, 0, 1, 2, 0, 0, 2, 1]);
const KIND_2: [u8; 0x28] = kind_table([2, 0, 2, 0, 1, 1, 1, 1, 1, 0]);
const KIND_3: [u8; 0x28] = kind_table([1, 1, 1, 1, 0, 1, 1, 1, 1, 0]);

const fn kind_table(words: [u8; 10]) -> [u8; 0x28] {
    let mut out = [0u8; 0x28];
    let mut i = 0;
    while i < 10 {
        out[i * 4] = words[i];
        i += 1;
    }
    out
}

/// The mesh a description names (`desc + 8`): `0xa780f0` accepts the dynamic mesh B (`manager + 0x24810`), the
/// static mesh (`+0x3f8`) and the meshes of the list `+0x48c28`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerMesh {
    /// `0xffffffff` (the value `0xa73b40` leaves).
    Unset,
    Dynamic,
    Static,
    /// A mesh of the list `+0x48c28` (not modeled).
    Listed,
    /// Any other mesh: `0xa780f0` returns 2 with the id 0.
    Unknown,
}

/// The layer description (0x38 bytes) `0xa84f50` fills for `0xa780f0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerDesc {
    /// `+0`: the movement kind (`0xb86b70`), -1 when unset.
    pub kind: i32,
    /// `+8`.
    pub mesh: LayerMesh,
    /// `+0x10` (byte).
    pub flag_10: u8,
    /// `+0x14..+0x24`.
    pub words_14: [u32; 4],
    /// `+0x24`: players whose class byte becomes 1 (`+0x18 + bit`).
    pub mask_24: u32,
    /// `+0x28`: players whose class byte becomes 2 (`+0x28 + bit`).
    pub mask_28: u32,
    /// `+0x2c` and `+0x30`: copied to the layer `+0x5c` / `+0x60`.
    pub word_2c: u32,
    pub word_30: u32,
    /// `+0x34..+0x38`: copied to the layer `+0..+4` as booleans.
    pub bools: [u8; 4],
}

impl LayerDesc {
    /// `0xa73b40`.
    pub fn new() -> Self {
        Self {
            kind: -1,
            mesh: LayerMesh::Unset,
            flag_10: 0,
            words_14: [0; 4],
            mask_24: 0,
            mask_28: 0,
            word_2c: 0,
            word_30: 0,
            bools: DEFAULT_DESC_BOOLS,
        }
    }

    /// `0xa84f50(&out, unit)`: the description of a unit's ground layer on mesh B.
    /// - `kind`: `0xb86b70(unit)`;
    /// - `player`: unit `+0x44`;
    /// - `hostile_flag`: unit `+0x30` bit 16 set and `+0x14f & 8` clear;
    /// - `player_blocks`: from the player record `0x9bad60(unit)`: type `+0x1d == 2`, or type 1 with the unit type
    ///   flag `+0xe1 & 4` and (record bit 0 clear or record bit 9 set);
    /// - `alliance_mask`: `[0x35a2060 + player * 4]`, needed only when `hostile_flag` is set.
    pub fn for_unit(
        kind: i32,
        player: u8,
        hostile_flag: bool,
        player_blocks: bool,
        alliance_mask: Option<u32>,
    ) -> Result<Self, &'static str> {
        let mut desc = Self::new();
        desc.kind = kind;
        desc.mesh = LayerMesh::Dynamic;
        if kind == 5 {
            desc.mask_24 = 1u32.wrapping_shl(u32::from(player & 0x1f));
        }
        if hostile_flag {
            let mask = !alliance_mask.ok_or("0xa84f50 needs the alliance mask [0x35a2060 + player * 4]")?;
            if player_blocks {
                desc.mask_28 = mask;
            } else {
                desc.word_2c = mask;
                desc.word_30 = 1;
            }
        }
        Ok(desc)
    }
}

impl Default for LayerDesc {
    fn default() -> Self {
        Self::new()
    }
}

/// The layer object after `0xa73780`.
pub fn default_layer() -> NavLayer {
    let mut bytes = [0u8; LAYER_SIZE];
    bytes[4..0x14].copy_from_slice(&DEFAULT_STEPS);
    bytes[0x14..0x3a].copy_from_slice(&DEFAULT_CLASSES);
    NavLayer { bytes }
}

fn set_tracked(l: &mut [u8; LAYER_SIZE], at: usize, value: u8) {
    if l[at] != value {
        l[at] = value;
        l[0x64] |= 1;
    }
}

/// `0xa840d0(layer, kind)`.
pub fn set_kind(layer: &mut NavLayer, kind: i32) {
    let l = &mut layer.bytes;
    l[0x48..0x4c].copy_from_slice(&kind.to_le_bytes());
    let t = match kind {
        2 => &KIND_2,
        3 => &KIND_3,
        _ => &KIND_OTHER,
    };
    l[2] = t[0x10];
    l[3] = t[0x24];
    for (at, from) in [(6, 0), (7, 0x14), (0xa, 4), (0xb, 0x18), (0xe, 8), (0xf, 0x1c), (0x12, 0xc), (0x13, 0x20)] {
        set_tracked(l, at, t[from]);
    }
}

/// `0xa7aaa0(layer, manager, desc)`.
pub fn build_layer(layer: &mut NavLayer, desc: &LayerDesc) {
    {
        let l = &mut layer.bytes;
        if l[0x64] & 1 != 0 {
            l[0x64] &= 0xfe;
            l[4..0x14].copy_from_slice(&DEFAULT_STEPS);
        }
        if l[0x64] & 2 != 0 {
            l[0x64] &= 0xfd;
            l[0x14..0x3a].copy_from_slice(&DEFAULT_CLASSES);
        }
        for i in 0..4 {
            l[i] = u8::from(desc.bools[i] != 0);
        }
        for (i, w) in desc.words_14.iter().enumerate() {
            l[0x4c + 4 * i..0x50 + 4 * i].copy_from_slice(&w.to_le_bytes());
        }
    }
    set_kind(layer, desc.kind);
    let l = &mut layer.bytes;
    l[0x5c..0x60].copy_from_slice(&desc.word_2c.to_le_bytes());
    l[0x60..0x64].copy_from_slice(&desc.word_30.to_le_bytes());
    if desc.mask_24 != 0 || desc.mask_28 != 0 {
        l[0x64] |= 2;
    } else {
        l[0x64] &= 0xfd;
    }
    if l[0x64] & 2 != 0 {
        for bit in 0..16 {
            if desc.mask_24 >> bit & 1 != 0 {
                l[0x18 + bit] = 1;
            }
            if desc.mask_28 >> bit & 1 != 0 {
                l[0x28 + bit] = 2;
            }
        }
    }
    if desc.flag_10 == 0 {
        l[0x38] = l[0x18];
    } else {
        l[0x38] = 1;
        l[0x64] |= 2;
    }
    // +0x40: the value of the list +0x48c28 for the mesh, else 0 (see the module notes).
    l[0x40..0x48].fill(0);
}

/// The 8 layer slots of the manager and the slot counter `+2`.
#[derive(Clone, Debug)]
pub struct LayerTable {
    /// `manager + 2`.
    pub next: u16,
    /// `manager + 8 + e * 0x70`.
    pub ids: [u32; 8],
    /// `manager + 0x10 + e * 0x70`.
    pub layers: [NavLayer; 8],
}

impl Default for LayerTable {
    fn default() -> Self {
        Self::new()
    }
}

impl LayerTable {
    /// The table after the allocation and `0xa73780`.
    pub fn new() -> Self {
        Self { next: 0, ids: [0; 8], layers: std::array::from_fn(|_| default_layer()) }
    }

    /// `0xa780f0(manager, &desc, &id)`: the result code (0: unset, 2: unknown mesh, 3: built) and the id.
    /// `counter` is the low byte of the manager `+0`.
    pub fn acquire(&mut self, counter: u8, desc: &LayerDesc) -> (u32, u32) {
        if desc.mesh == LayerMesh::Unset || desc.kind == -1 {
            return (0, 0);
        }
        if desc.mesh == LayerMesh::Unknown {
            return (2, 0);
        }
        let mut slot = self.next;
        if slot == 7 {
            slot = 0;
        }
        self.next = slot + 1;
        let e = usize::from(slot);
        build_layer(&mut self.layers[e], desc);
        let generation = ((self.ids[e] >> 16) as u8).wrapping_add(1);
        let id = u32::from(slot) | u32::from(generation) << 16 | u32::from(counter) << 24;
        self.ids[e] = id;
        (3, id)
    }

    /// The layer object of an id (`0xa73a10` and the other query handles): `manager + 0x10 + (id & 0xffff) * 0x70`,
    /// or `+0x390` when the id equals `[manager + 0x388]` (`word_388`; not modeled: `None`).
    pub fn get(&self, id: u32, word_388: u32) -> Option<&NavLayer> {
        if id == word_388 {
            return None;
        }
        self.layers.get((id & 0xffff) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The image bytes the defaults come from.
    #[test]
    fn defaults_match_the_image() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.codex-local/graphics-capture/big_98785_04/image_r0/HeroesOfTheStorm_x64.exe.7ff6f08f0000.pe"
        );
        let Ok(pe) = std::fs::read(path) else {
            eprintln!("skipped: {path} is missing");
            return;
        };
        assert_eq!(pe[0x2f71428..0x2f71438], DEFAULT_STEPS);
        assert_eq!(pe[0x26b1458..0x26b147e], DEFAULT_CLASSES);
        assert_eq!(pe[0x2f71414..0x2f71418], DEFAULT_DESC_BOOLS);
        assert_eq!(pe[0x26b13e0..0x26b1408], KIND_OTHER);
        assert_eq!(pe[0x26b1408..0x26b1430], KIND_2);
        assert_eq!(pe[0x26b1430..0x26b1458], KIND_3);
    }

    /// The recorded ids of loops 68..73 (`navq/p.hsim.planner.jsonl`): the k-th acquisition of the game.
    #[test]
    fn ids_follow_the_recorded_sequence() {
        let mut table = LayerTable::new();
        let desc = LayerDesc::for_unit(0, 1, false, false, None).unwrap();
        let ids: Vec<u32> = (0..36).map(|_| table.acquire(0x49, &desc).1).collect();
        for (k, want) in [
            (0, 0x4901_0000),
            (3, 0x4901_0003),
            (6, 0x4901_0006),
            (9, 0x4902_0002),
            (15, 0x4903_0001),
            (21, 0x4904_0000),
            (27, 0x4904_0006),
            (29, 0x4905_0001),
            (35, 0x4906_0000),
        ] {
            assert_eq!(ids[k], want, "call {k}");
        }
    }

    /// The hero's layer (kind 0, player 1, no hostile flag) as recorded in `navq/astar.bin` (bytes `+0x40..+0x48`,
    /// a pointer, are not compared).
    #[test]
    fn hero_layer_matches_the_recording() {
        let recorded = "010001010201020200010000000102000001000200010203020202020202020202020202020202020101010101010101\
                        010101010101010102010000000000002848fd8cf47f0000000000000000000000000000000000000000000000000000\
                        0000000000000000";
        let want: Vec<u8> = (0..LAYER_SIZE).map(|i| u8::from_str_radix(&recorded[2 * i..2 * i + 2], 16).unwrap()).collect();
        let mut table = LayerTable::new();
        let desc = LayerDesc::for_unit(0, 1, false, false, None).unwrap();
        let (code, id) = table.acquire(0x49, &desc);
        assert_eq!((code, id), (3, 0x4901_0000));
        let mut got = table.layers[0].bytes;
        got[0x40..0x48].copy_from_slice(&want[0x40..0x48]);
        assert_eq!(got.to_vec(), want);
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
