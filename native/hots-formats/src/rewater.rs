//! Water laid over blocks of a map, in the members of its archive: the map editor's rivers.
//!
//! `t3Water`: behind 32 bytes, with the number of regions in the third word, 56 for each region: the water's name in the game's data (`CWater`) and
//! its sides in cells, always by eights; no block has two (the four of the game's fifteen maps that have water, 27.12.2026). How high a water stands
//! its entry says, so each height is an entry of the map's own, made from the game's one it is to look like.
use crate::mpq_write::Member;
use crate::repaint::add_entries;
use crate::reshape::{find, word};
use std::collections::BTreeSet;

const FRONT: usize = 32;
const EACH: usize = 56;
const BLOCK: i32 = 8;

/// Blocks of eight by eight cells under one water.
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    /// A `CWater` of the game's data.
    pub look: String,
    pub height: f32,
    pub blocks: BTreeSet<[i32; 2]>,
}
/// As few rectangles as whole rows give: left, bottom, right, top.
fn sides(blocks: &BTreeSet<[i32; 2]>) -> Vec<[i32; 4]> {
    let mut left: BTreeSet<[i32; 2]> = blocks.iter().map(|[x, y]| [*y, *x]).collect();
    let mut all = Vec::new();
    while let Some([y, x]) = left.first().copied() {
        let right = (x..).find(|x| !left.contains(&[y, *x])).unwrap_or(x + 1);
        let top = (y..).find(|y| (x..right).any(|x| !left.contains(&[*y, x]))).unwrap_or(y + 1);
        for y in y..top {
            (x..right).for_each(|x| drop(left.remove(&[y, x])));
        }
        all.push([x, y, right, top]);
    }
    all
}
/// The blocks that have water of the map's own keep it.
pub fn rewater(members: &mut Vec<Member>, pools: &[Pool]) -> Result<(), String> {
    if pools.iter().all(|pool| pool.blocks.is_empty()) {
        return Ok(());
    }
    let water = find(members, "t3Water")?;
    let broken = || "t3Water: не та запись".to_owned();
    let count = word(&water.bytes, 8)? as usize;
    let end = count.checked_mul(EACH).map(|long| FRONT + long).filter(|end| water.bytes.starts_with(b"WATR") && *end <= water.bytes.len()).ok_or_else(broken)?;
    let own: Vec<[f32; 4]> = water.bytes[FRONT..end].chunks_exact(EACH).map(|one| std::array::from_fn(|k| f32::from_le_bytes([one[40 + 4 * k], one[41 + 4 * k], one[42 + 4 * k], one[43 + 4 * k]]))).collect();
    let is_free = |[x, y]: &[i32; 2]| {
        let [left, bottom, right, top] = [x * BLOCK, y * BLOCK, (x + 1) * BLOCK, (y + 1) * BLOCK].map(|k| k as f32);
        *x >= 0 && *y >= 0 && !own.iter().any(|own| own[0] < right && own[2] > left && own[1] < top && own[3] > bottom)
    };
    let (mut entries, mut regions) = (String::new(), Vec::new());
    for (k, pool) in pools.iter().enumerate() {
        if pool.look.is_empty() || pool.look.contains(['"', '<', '&']) {
            return Err(format!("название воды «{}»", pool.look));
        }
        let name = format!("TankFieldWater{}", k + 1);
        entries += &format!("    <CWater id=\"{name}\" parent=\"{}\">\r\n        <State index=\"0\">\r\n            <Height value=\"{:.6}\"/>\r\n        </State>\r\n    </CWater>\r\n", pool.look, pool.height);
        for sides in sides(&pool.blocks.iter().copied().filter(is_free).collect()) {
            let mut one = [0u8; EACH];
            one[..name.len()].copy_from_slice(name.as_bytes());
            sides.iter().enumerate().for_each(|(k, side)| one[40 + 4 * k..44 + 4 * k].copy_from_slice(&((side * BLOCK) as f32).to_le_bytes()));
            regions.push(one);
        }
    }
    water.bytes[8..12].copy_from_slice(&((count + regions.len()) as u32).to_le_bytes());
    water.bytes.splice(end..end, regions.concat());
    add_entries(members, "WaterData.xml", &entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arena, arena_river, stormmap::parse_water};
    use hots_game_data::Blob;

    fn regions(members: &[Member]) -> Vec<(String, [f32; 4])> {
        let bytes = members.iter().find(|member| member.name == "t3Water").unwrap().bytes.clone();
        parse_water(&Blob::from_vec(bytes)).unwrap().iter().map(|one| (one.water_id.to_string(), one.bounds)).collect()
    }
    #[test]
    fn every_block_is_under_one_rectangle() {
        let blocks: BTreeSet<[i32; 2]> = (0..12).flat_map(|x| (x / 2..x / 2 + 3).map(move |y| [x, y])).chain([[20, 4], [20, 5]]).collect();
        let mut seen = BTreeSet::new();
        for [left, bottom, right, top] in sides(&blocks) {
            for y in bottom..top {
                (left..right).for_each(|x| assert!(seen.insert([x, y])));
            }
        }
        assert_eq!(seen, blocks);
    }
    #[test]
    fn water_comes_with_an_entry_of_its_height_and_the_maps_own_stays() {
        let pool = |blocks: &[[i32; 2]]| Pool { look: "KingsCrestGardens".into(), height: 7.25, blocks: blocks.iter().copied().collect() };
        let mut members = arena::members(&Default::default());
        rewater(&mut members, &[]).unwrap();
        assert!(regions(&members).is_empty());
        rewater(&mut members, &[pool(&[[3, 4], [4, 4]]), pool(&[[7, 1]])]).unwrap();
        assert_eq!(regions(&members), [("TankFieldWater1".to_owned(), [24.0, 32.0, 40.0, 40.0]), ("TankFieldWater2".to_owned(), [56.0, 8.0, 64.0, 16.0])]);
        let data = members.iter().find(|member| member.name.ends_with("WaterData.xml")).unwrap();
        let text = String::from_utf8(data.bytes.clone()).unwrap();
        assert!(text.contains("parent=\"KingsCrestGardens\"") && text.contains("7.250000"));

        let mut river = arena_river::members(&Default::default());
        let was = regions(&river);
        let [x, y] = [was[0].1[0], was[0].1[1]].map(|side| side as i32 / BLOCK);
        rewater(&mut river, &[pool(&[[x, y]])]).unwrap();
        assert_eq!(regions(&river), was);
        assert_eq!(river.iter().filter(|member| member.name.ends_with("WaterData.xml")).count(), 1);
        assert!(rewater(&mut river, &[Pool { look: "<".into(), ..pool(&[[0, 0]]) }]).is_err());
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
