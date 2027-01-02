//! How the game's own maps hide heroes in bushes: the cells painted `Vsh`, how they lie together, and which decorations stand on them. For measuring alone.
//! survey_bushes MAP...
use hots_formats::stormmap::{parse_placed_objects, PlacedObjectKind};
use hots_game_data::StormMapStorage;
use std::collections::{BTreeMap, HashSet};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in std::env::args().skip(1) {
        let map = StormMapStorage::open(&path)?;
        let size = map.read_member("t3SyncCliffLevel")?;
        let word = |at: usize| u32::from_le_bytes(size.bytes()[at..at + 4].try_into().unwrap()) as usize;
        let (wide, high) = (word(8), word(12));
        let layer = |name: &str| -> HashSet<(i32, i32)> {
            let Ok(blob) = map.read_member(name) else { return HashSet::new() };
            let bits = blob.bytes().get(4..).unwrap_or_default().to_vec();
            (0..wide * high).filter(|k| bits.get(*k).is_some_and(|bits| *bits != 0)).map(|k| ((k % wide) as i32, (k / wide) as i32)).collect()
        };
        let (shrub, blind, unseen) = (layer("CellAttribute_Vsh"), layer("CellAttribute_Vbl"), layer("CellAttribute_Vur"));
        println!("## {path} {wide}x{high}: Vsh {} Vbl {} Vur {}", shrub.len(), blind.len(), unseen.len());
        // what is shut hides what is behind it: how much of it, and how far from what is open
        let shut = layer("CellAttribute_Pnp");
        let mut far = vec![if shut.is_empty() { 0 } else { i32::MAX }; wide * high];
        let mut ahead: std::collections::VecDeque<(i32, i32)> = (0..wide * high).map(|k| ((k % wide) as i32, (k / wide) as i32)).filter(|cell| !shut.contains(cell)).collect();
        ahead.iter().for_each(|(x, y)| far[*y as usize * wide + *x as usize] = 0);
        while let Some((x, y)) = ahead.pop_front() {
            for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if a >= 0 && b >= 0 && (a as usize) < wide && (b as usize) < high && far[b as usize * wide + a as usize] == i32::MAX {
                    far[b as usize * wide + a as usize] = far[y as usize * wide + x as usize] + 1;
                    ahead.push_back((a, b));
                }
            }
        }
        let by: Vec<String> = (0..8).map(|k| {
            let all: Vec<_> = (0..wide * high).filter(|at| if k == 7 { far[*at] >= 7 } else { far[*at] == k }).map(|at| ((at % wide) as i32, (at / wide) as i32)).collect();
            format!("{k}: {}% of {}", all.iter().filter(|cell| blind.contains(cell)).count() * 100 / all.len().max(1), all.len())
        }).collect();
        println!("  shut {}; blind by how far a cell lies in it: {}", shut.len(), by.join(", "));
        let (mut left, mut groups) = (shrub.clone(), Vec::new());
        while let Some(first) = left.iter().min().copied() {
            let (mut ahead, mut group) = (vec![first], Vec::new());
            left.remove(&first);
            while let Some((x, y)) = ahead.pop() {
                group.push((x, y));
                for near in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1), (x + 1, y + 1), (x - 1, y - 1), (x + 1, y - 1), (x - 1, y + 1)] {
                    if left.remove(&near) { ahead.push(near) }
                }
            }
            groups.push(group);
        }
        groups.sort_by_key(|group| std::cmp::Reverse(group.len()));
        println!("groups {}: cells {:?}", groups.len(), groups.iter().map(Vec::len).collect::<Vec<_>>());
        for group in groups.iter().step_by((groups.len() / 6).max(1)) {
            let of = |k: fn(&(i32, i32)) -> i32| (group.iter().map(k).min().unwrap(), group.iter().map(k).max().unwrap());
            println!("  {} cells x {:?} y {:?}", group.len(), of(|c| c.0), of(|c| c.1));
        }
        let mut on: BTreeMap<String, (usize, usize, f32)> = BTreeMap::new();
        for one in parse_placed_objects(&map.read_member("Objects")?)?.iter().filter(|one| one.kind == PlacedObjectKind::Doodad) {
            let told = on.entry(one.object_type.to_string()).or_default();
            told.1 += 1;
            if shrub.contains(&(one.position[0] as i32, one.position[1] as i32)) {
                (told.0, told.2) = (told.0 + 1, told.2 + one.scale[0]);
            }
        }
        let mut on: Vec<_> = on.into_iter().filter(|one| one.1 .0 > 2).collect();
        on.sort_by_key(|one| std::cmp::Reverse(one.1 .0));
        on.iter().take(12).for_each(|(name, (on, all, scale))| println!("  {on}/{all} {name} x{:.2}", scale / *on as f32));
    }
    Ok(())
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
