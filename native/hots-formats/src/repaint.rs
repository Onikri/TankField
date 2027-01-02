//! The paint of a map's ground, read from the members of its archive and written into them: what the map editor's user painted over any ground.
//!
//! `t3TextureMasks`: eight points a cell, eight layers of four bits, each layer in blocks of 64 by 64 points; the eight of a point make 15 together
//! (fifteen maps of the game, 26.12.2026). Which textures the layers are: `t3Terrain.xml` has
//! up to eight sets of eight and the set of each block of eight by eight cells. The order in that list counts, not the one of the set in the game's
//! data: they are not the same on twelve of the fifteen maps. `t3SyncTextureInfo` has the names again and each cell's strongest layer.
use crate::mpq_write::Member;
use crate::reshape::{find, word};
use std::collections::BTreeMap;

const LAYERS: usize = 8;
/// Points along a side of a block, and the bytes a layer has for one.
const SIDE: usize = 64;
const BLOCK: usize = SIDE * SIDE / 2;
const FRONT: usize = 64;

/// The paint as a map has it.
#[derive(Clone, Debug, Default)]
pub struct Paint {
    /// In blocks of eight by eight cells.
    pub wide: usize,
    pub high: usize,
    /// The eight parts of each point, the first layer in the lowest four bits, row by row from below.
    points: Vec<u32>,
    /// Eight for each set.
    pub textures: Vec<String>,
    /// At so many points each of them is seen.
    pub used: Vec<u32>,
    /// The set of each block.
    pub sets: Vec<u8>,
    /// How often a texture lies on a side of the map.
    pub tiles: [f32; 2],
    /// Textures the map itself defines: the name and the picture's file.
    pub own: Vec<(String, String)>,
}
impl Paint {
    pub fn point(&self, x: usize, y: usize) -> u32 {
        if x < self.wide * SIDE && y < self.high * SIDE { self.points[y * self.wide * SIDE + x] } else { 0 }
    }
    pub fn set(&self, [x, y]: [i32; 2]) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.wide && y < self.high).then(|| self.sets[y * self.wide + x].into())
    }
    pub fn read(members: &[Member]) -> Result<Self, String> {
        let of = |name: &str| members.iter().find(|member| member.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("в карте нет {name}"));
        let masks = &of("t3TextureMasks")?.bytes;
        let [wide, high] = size(masks)?;
        let mut points = vec![0u32; wide * high * SIDE * SIDE];
        for layer in 0..LAYERS {
            for (block, bytes) in masks[FRONT + layer * wide * high * BLOCK..][..wide * high * BLOCK].chunks_exact(BLOCK).enumerate() {
                let (left, bottom) = (block % wide * SIDE, block / wide * SIDE);
                for (row, bytes) in bytes.chunks_exact(SIDE / 2).enumerate() {
                    let from = (bottom + row) * wide * SIDE + left;
                    for (pair, byte) in points[from..from + SIDE].chunks_exact_mut(2).zip(bytes) {
                        pair[0] |= u32::from(byte >> 4) << (4 * layer);
                        pair[1] |= u32::from(byte & 15) << (4 * layer);
                    }
                }
            }
        }
        let terrain = text(of("t3Terrain.xml")?)?;
        let xml = roxmltree::Document::parse(terrain).map_err(|why| format!("t3Terrain.xml: {why}"))?;
        let list = |list: &str, value: &str| -> Vec<String> {
            let all = xml.descendants().find(|node| node.has_tag_name(list)).into_iter().flat_map(|list| list.children().filter(|node| node.is_element()));
            all.map(|node| node.attribute(value).unwrap_or("").to_owned()).collect()
        };
        let textures = list("textureList", "name");
        let mut sets: Vec<u8> = list("blockTextureSetList", "tileSet").iter().map(|set| set.parse().unwrap_or(0)).collect();
        sets.resize(wide * high, 0);
        let mut used = vec![0u32; textures.len()];
        for (block, set) in sets.iter().enumerate() {
            let (left, bottom) = (block % wide * SIDE, block / wide * SIDE);
            let rows = (bottom..bottom + SIDE).map(|y| &points[y * wide * SIDE + left..][..SIDE]);
            for point in rows.flatten() {
                (0..LAYERS).filter(|k| point >> (4 * k) & 15 != 0).for_each(|k| if let Some(used) = used.get_mut(usize::from(*set) * LAYERS + k) { *used += 1 });
            }
        }
        let tiles = xml.descendants().find_map(|node| node.attribute("uvtiling")).unwrap_or("");
        let tiles: Vec<f32> = tiles.split_whitespace().filter_map(|number| number.parse().ok()).collect();
        let own = members.iter().filter(|member| member.name.to_ascii_lowercase().ends_with("terraintexdata.xml")).filter_map(|member| {
            let text = text(member).ok()?.trim_start_matches('\u{feff}').to_owned();
            let xml = roxmltree::Document::parse(&text).ok()?;
            let picture = |node: &roxmltree::Node| Some((node.attribute("id")?.to_owned(), node.children().find(|n| n.has_tag_name("Texture"))?.attribute("value")?.to_owned()));
            Some(xml.descendants().filter(|node| node.has_tag_name("CTerrainTex")).filter_map(|node| picture(&node)).collect::<Vec<_>>())
        }).flatten().collect();
        Ok(Self { wide, high, points, textures, used, sets, tiles: [tiles.first().copied().unwrap_or(1.0), tiles.get(1).copied().unwrap_or(1.0)], own })
    }
}
fn text(member: &Member) -> Result<&str, String> {
    std::str::from_utf8(&member.bytes).map_err(|_| format!("{} не читается", member.name))
}
/// In blocks.
fn size(masks: &[u8]) -> Result<[usize; 2], String> {
    let [wide, high] = [word(masks, 12)? as usize, word(masks, 16)? as usize];
    let whole = wide.checked_mul(high).and_then(|n| n.checked_mul(LAYERS / 2)).and_then(|n| n.checked_add(FRONT));
    if !masks.starts_with(b"MASK") || wide % SIDE != 0 || high % SIDE != 0 || whole.is_none_or(|whole| masks.len() < whole) {
        return Err("t3TextureMasks: не та запись".to_owned());
    }
    Ok([wide / SIDE, high / SIDE])
}

/// What is seen where so much is painted over the ground: `over` takes its parts of 15, the ground keeps its own shares of the rest.
pub fn mixed(ground: u32, over: u32) -> u32 {
    if over == 0 {
        return ground;
    }
    let of = |point: u32| -> [u32; 8] { std::array::from_fn(|k| point >> (4 * k) & 15) };
    let (below, mut part) = (of(ground), of(over));
    let (left, sum) = (15u32.saturating_sub(part.iter().sum()), below.iter().sum::<u32>());
    if left > 0 && sum > 0 {
        let mut rest = [0; 8];
        for k in 0..8 {
            part[k] += below[k] * left / sum;
            rest[k] = below[k] * left % sum;
        }
        while part.iter().sum::<u32>() < 15 {
            let most = (0..8).rev().max_by_key(|k| rest[*k]).unwrap_or(0);
            part[most] += 1;
            rest[most] = 0;
        }
    }
    part.iter().enumerate().map(|(k, part)| (*part).min(15) << (4 * k)).sum()
}

/// Entries of one of the game's catalogs that the map brings with it: into its file of them, or a new one.
pub(crate) fn add_entries(members: &mut Vec<Member>, file: &str, entries: &str) -> Result<(), String> {
    let name = format!("base.stormdata\\GameData\\{file}");
    match members.iter_mut().find(|member| member.name.replace('/', "\\").eq_ignore_ascii_case(&name)) {
        Some(member) => {
            let mut text = text(member)?.to_owned();
            let end = text.rfind("</Catalog>").ok_or_else(|| format!("{file}: нет конца"))?;
            text.insert_str(end, entries);
            member.bytes = text.into_bytes();
        }
        None => members.push(Member { name, bytes: format!("<?xml version=\"1.0\" encoding=\"us-ascii\"?>\r\n<Catalog>\r\n{entries}</Catalog>\r\n").into_bytes() }),
    }
    Ok(())
}
/// The map's own entries for textures that the game's data has none for: the name, the picture; the bumps lie beside it in a file that ends in `normal`.
fn define(members: &mut Vec<Member>, new: &[(String, String)]) -> Result<(), String> {
    if new.is_empty() {
        return Ok(());
    }
    let one = |(name, picture): &(String, String)| {
        let bumps = picture.strip_suffix(".dds").unwrap_or(picture);
        format!("    <CTerrainTex id=\"{name}\">\r\n        <Texture value=\"{picture}\"/>\r\n        <Normalmap value=\"{bumps}normal.dds\"/>\r\n    </CTerrainTex>\r\n")
    };
    let entries: String = new.iter().map(one).collect();
    if entries.contains('&') {
        return Err("название текстуры".to_owned());
    }
    add_entries(members, "TerrainTexData.xml", &entries)
}

/// `over`: a block's points as they were painted, None: nothing there. `textures`: other names in some places of the map's list; `new`: those of them
/// that the game's data has no entry for, with their pictures.
pub fn repaint<'a>(members: &mut Vec<Member>, over: impl Fn([i32; 2]) -> Option<&'a [u32]>, textures: &BTreeMap<u8, String>, new: &[(String, String)]) -> Result<(), String> {
    let plain = Paint::read(members)?;
    let masks = find(members, "t3TextureMasks")?;
    // the strongest layer of each cell that was painted
    let mut strongest: Vec<([usize; 2], u32)> = Vec::new();
    for block in 0..plain.wide * plain.high {
        let at = [block % plain.wide, block / plain.wide];
        let Some(over) = over(at.map(|k| k as i32)) else { continue };
        if over.len() != SIDE * SIDE {
            return Err("квадрат краски не той величины".to_owned());
        }
        let mut cells = [[0u32; LAYERS]; 64];
        let mut touched = [false; 64];
        for (k, over) in over.iter().enumerate() {
            let (x, y) = (k % SIDE, k / SIDE);
            let is = mixed(plain.point(at[0] * SIDE + x, at[1] * SIDE + y), *over);
            let cell = y / 8 * 8 + x / 8;
            touched[cell] |= *over != 0;
            for (layer, sum) in cells[cell].iter_mut().enumerate() {
                let part = is >> (4 * layer) & 15;
                *sum += part;
                if *over != 0 {
                    let byte = &mut masks.bytes[FRONT + (layer * plain.wide * plain.high + block) * BLOCK + k / 2];
                    *byte = if k % 2 == 0 { *byte & 0x0f | (part as u8) << 4 } else { *byte & 0xf0 | part as u8 };
                }
            }
        }
        for (cell, sums) in cells.iter().enumerate().filter(|(cell, _)| touched[*cell]) {
            // of two alike the upper one: so it is in the arena, and in the game's maps no less often than the lower
            let most = (0..LAYERS).max_by_key(|layer| sums[*layer]).unwrap_or(0);
            strongest.push(([at[0] * 8 + cell % 8, at[1] * 8 + cell / 8], most as u32));
        }
    }

    let info = find(members, "t3SyncTextureInfo")?;
    let [wide, high, sets] = [word(&info.bytes, 8)? as usize, word(&info.bytes, 12)? as usize, word(&info.bytes, 16)? as usize];
    let broken = || "t3SyncTextureInfo: не та запись".to_owned();
    let mut at = 20;
    let mut names = Vec::new();
    for place in 0..sets * LAYERS {
        let long = info.bytes.get(at..).and_then(|rest| rest.iter().position(|byte| *byte == 0)).ok_or_else(broken)?;
        match u8::try_from(place).ok().and_then(|place| textures.get(&place)) {
            Some(name) => names.extend(name.as_bytes()),
            None => names.extend(&info.bytes[at..at + long]),
        }
        names.push(0);
        at += long + 1;
    }
    if !info.bytes.starts_with(b"RTXT") || [wide, high] != [plain.wide * 8, plain.high * 8] || info.bytes.len() < at + wide * high * 8 {
        return Err(broken());
    }
    for ([x, y], layer) in strongest {
        let from = at + (y * wide + x) * 8;
        info.bytes[from..from + 4].copy_from_slice(&layer.to_le_bytes());
    }
    info.bytes.splice(20..at, names);

    if !textures.is_empty() {
        let xml = find(members, "t3Terrain.xml")?;
        let mut text = text(xml)?.to_owned();
        let from = text.find("<textureList").ok_or("t3Terrain.xml: нет textureList")?;
        for (place, name) in textures {
            let one = format!("<texture i=\"{place}\"");
            let start = from + text[from..].find(&one).ok_or_else(|| format!("в карте нет места {place} для текстуры"))?;
            let long = text[start..].find("/>").ok_or("t3Terrain.xml обрывается")?;
            if name.contains(['"', '<', '&']) {
                return Err(format!("название текстуры «{name}»"));
            }
            text.replace_range(start..start + long, &format!("{one} name=\"{name}\""));
        }
        xml.bytes = text.into_bytes();
    }
    define(members, new)
}

/// The pictures of all textures so many times as large as they were on the map (`uvtiling`: how many of them lie side by side over all of it, and
/// where the first begins).
pub fn stretch(members: &mut [Member], by: f32) -> Result<(), String> {
    let xml = members.iter_mut().find(|member| member.name.eq_ignore_ascii_case("t3Terrain.xml")).ok_or("на карте нет t3Terrain.xml")?;
    let text = text(xml)?;
    const NAME: &str = "uvtiling=\"";
    let from = text.find(NAME).ok_or("t3Terrain.xml: нет uvtiling")? + NAME.len();
    let long = text[from..].find('"').ok_or("t3Terrain.xml обрывается")?;
    let numbers: Vec<f32> = text[from..from + long].split_whitespace().filter_map(|number| number.parse().ok()).collect();
    if numbers.len() != 4 || !(0.1..=10.0).contains(&by) {
        return Err("t3Terrain.xml: не тот uvtiling".to_owned());
    }
    let new: String = numbers.iter().map(|number| format!("{:.6} ", number / by)).collect();
    xml.bytes = format!("{}{new}{}", &text[..from], &text[from + long..]).into_bytes();
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_larger_pattern_lies_fewer_times_over_the_map() {
        let mut members = arena::members(&Default::default());
        stretch(&mut members, 2.0).unwrap();
        assert_eq!(Paint::read(&members).unwrap().tiles, [9.0, 7.5]);
    }
    use super::*;
    use crate::{arena, stormmap::TextureMasks};
    use hots_game_data::Blob;

    fn bytes(members: &[Member], name: &str) -> Vec<u8> {
        members.iter().find(|member| member.name == name).unwrap().bytes.clone()
    }
    #[test]
    fn what_lies_over_the_ground_takes_its_part_and_the_rest_stays() {
        assert_eq!(mixed(0x0000_00f0, 0), 0xf0);
        assert_eq!(mixed(0x0000_00f0, 0xf000), 0xf000);
        assert_eq!(mixed(0x0000_00f0, 0x8000), 0x8070);
        assert_eq!(mixed(0x0000_0069, 0x5000), 0x5046); // 9 and 6 of 15 share what is left: 6 and 4
        assert_eq!(mixed(0x0000_00ff, 0x5000), 0x5055); // were there 30, each would give as much
        for over in [0x1234, 0x7, 0x0100_0203] {
            let is = mixed(0x0123_4500, over);
            assert_eq!((0..8).map(|k| is >> (4 * k) & 15).sum::<u32>(), 15);
        }
    }
    #[test]
    fn only_what_was_painted_changes_and_it_is_read_back() {
        let plain = arena::members(&Default::default());
        let was = Paint::read(&plain).unwrap();
        assert_eq!((was.wide, was.high, was.textures.len(), was.tiles), (24, 20, 64, [18.0, 15.0]));
        let same = |a: &[Member], b: &[Member], but: &[&str]| a.iter().zip(b).filter(|(a, _)| !but.contains(&a.name.as_str())).all(|(a, b)| a.bytes == b.bytes);
        let mut members = arena::members(&Default::default());
        // one whole texture at each point and nothing below it
        assert_eq!((was.used[..8].iter().sum::<u32>(), was.used[8..].iter().sum::<u32>()), (192 * 160 * 64, 0));
        repaint(&mut members, |_| None, &BTreeMap::new(), &[]).unwrap();
        assert!(same(&plain, &members, &[]));

        // the left half of a block whole, a corner of the next one by half
        let half: Vec<u32> = (0..4096).map(|k| if k % 64 < 32 { 15 << 20 } else { 0 }).collect();
        let corner: Vec<u32> = (0..4096).map(|k| if k == 0 { 7 << 24 } else { 0 }).collect();
        let over = |at: [i32; 2]| if at == [3, 5] { Some(&half[..]) } else if at == [4, 5] { Some(&corner[..]) } else { None };
        let textures = BTreeMap::from([(5, "storm_ravencourt_6".to_owned())]);
        repaint(&mut members, over, &textures, &[]).unwrap();
        assert!(same(&plain, &members, &["t3TextureMasks", "t3SyncTextureInfo", "t3Terrain.xml"]));
        let is = Paint::read(&members).unwrap();
        let old = TextureMasks::parse(&Blob::from_vec(bytes(&members, "t3TextureMasks"))).unwrap();
        for y in 0..is.high * SIDE {
            for x in 0..is.wide * SIDE {
                let over = over([x as i32 / 64, y as i32 / 64]).map_or(0, |over| over[y % 64 * 64 + x % 64]);
                assert_eq!(is.point(x, y), mixed(was.point(x, y), over), "{x} {y}");
            }
        }
        assert_eq!((old.layers[5][5 * 64 * old.width as usize + 3 * 64], old.layers[0][5 * 64 * old.width as usize + 3 * 64]), (15, 0));
        assert_eq!((is.textures[5].as_str(), &is.textures[4], &is.textures[13]), ("storm_ravencourt_6", &was.textures[4], &was.textures[13]));
        let (info, info_was) = (bytes(&members, "t3SyncTextureInfo"), bytes(&plain, "t3SyncTextureInfo"));
        let cells = |info: &[u8]| info[info.len() - 192 * 160 * 8..].chunks_exact(8).map(|cell| cell[0]).collect::<Vec<_>>();
        assert!(String::from_utf8_lossy(&info[..200]).contains("storm_ravencourt_6"));
        for (k, (is, was)) in cells(&info).iter().zip(cells(&info_was)).enumerate() {
            let (x, y) = (k % 192, k / 192);
            assert_eq!(*is, if (24..28).contains(&x) && (40..48).contains(&y) { 5 } else { was }, "{x} {y}");
        }
        assert!(repaint(&mut members, |_| None, &BTreeMap::from([(99, "x".to_owned())]), &[]).is_err());
    }
    #[test]
    fn a_texture_without_an_entry_gets_one_in_the_map() {
        let snow = ("storm_alterac_5".to_owned(), "assets\\textures\\storm_alterac_5.dds".to_owned());
        let sand = ("storm_zion_1".to_owned(), "assets\\textures\\storm_zion_1.dds".to_owned());
        let mut members = arena::members(&Default::default());
        for one in [&snow, &sand] {
            repaint(&mut members, |_| None, &BTreeMap::new(), std::slice::from_ref(one)).unwrap();
        }
        assert_eq!(members.iter().filter(|member| member.name.ends_with("TerrainTexData.xml")).count(), 1);
        assert_eq!(Paint::read(&members).unwrap().own, [snow, sand]);
        assert!(String::from_utf8(bytes(&members, "base.stormdata\\GameData\\TerrainTexData.xml")).unwrap().contains("storm_zion_1normal.dds"));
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
