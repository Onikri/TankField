//! A map's ground made higher or lower, shut or opened, in the members of its archive: what the map editor's user drew over any ground.
//!
//! `t3HeightMap` holds what is seen, `t3SyncHeightMap` what the simulation goes by; both get the same. A corner of the first is two numbers whose
//! sum is the height (0x11ea1a0): on the game's maps the first is the lie of the land about its standard height, the second the level of the cliff
//! under it, 0 and -8 (fifteen maps, 26.12.2026), so the land goes into the first.
use crate::mpq_write::Member;

/// The heights are in 1/256, as in `t3SyncHeightMap`.
const PARTS: f32 = 256.0;

pub(crate) fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(|| "файл земли обрывается".to_owned())
}
fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}
/// The size of the grid of corners behind the magic, and that the file is whole.
fn corners(member: &Member, magic: &[u8; 4], front: usize, each: usize) -> Result<[i32; 2], String> {
    let (wide, high) = (word(&member.bytes, 8)?, word(&member.bytes, 12)?);
    let whole = (wide as usize).checked_mul(high as usize).and_then(|n| n.checked_mul(each)).and_then(|n| n.checked_add(front));
    if !member.bytes.starts_with(magic) || whole.is_none_or(|whole| member.bytes.len() < whole) {
        return Err(format!("{}: не та запись", member.name));
    }
    Ok([wide as i32, high as i32])
}
pub(crate) fn find<'a>(members: &'a mut [Member], name: &str) -> Result<&'a mut Member, String> {
    members.iter_mut().find(|member| member.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("в карте нет {name}"))
}
/// How high the simulation has the corners of the cells, in 1/256, row by row from below, and how many there are.
pub fn heights(members: &[Member]) -> Result<([i32; 2], Vec<i32>), String> {
    let member = members.iter().find(|member| member.name.eq_ignore_ascii_case("t3SyncHeightMap")).ok_or("в карте нет t3SyncHeightMap")?;
    let size = corners(member, b"SMAP", 64, 4)?;
    let each = member.bytes[64..].chunks_exact(4).take((size[0] * size[1]) as usize);
    Ok((size, each.map(|corner| i32::from(i16::from_le_bytes([corner[0], corner[1]]))).collect()))
}
/// Where the value of the attribute stands in the text.
fn value(text: &str, name: &str) -> Result<std::ops::Range<usize>, String> {
    let front = format!("{name}=\"");
    let from = text.find(&front).ok_or_else(|| format!("t3Terrain.xml: нет {name}"))? + front.len();
    let long = text[from..].find('"').ok_or("t3Terrain.xml обрывается")?;
    Ok(from..from + long)
}

/// What stands on the map at a height of its own (`HeightAbsolute`: the decorations of the river, some of the game's maps') goes up and down with
/// the ground under it; the rest is put on the ground by the engine.
fn lift(objects: &str, higher: &impl Fn(i32, i32) -> i32) -> String {
    let under = |x: f32, y: f32| {
        let ([i, j], [u, v]) = ([x, y].map(|k| k.floor() as i32), [x, y].map(|k| k - k.floor()));
        let row = |j: i32| higher(i, j) as f32 * (1.0 - u) + higher(i + 1, j) as f32 * u;
        (row(j) * (1.0 - v) + row(j + 1) * v) / PARTS
    };
    let mut out = String::with_capacity(objects.len());
    let mut rest = objects;
    while let Some(from) = rest.find("<Object") {
        // to the next one: its flags stand between them
        let long = rest[from + 1..].find("<Object").map_or(rest.len(), |next| from + 1 + next);
        let (before, one) = (&rest[..from], &rest[from..long]);
        out.push_str(before);
        let is_absolute = one.split('<').any(|part| part.starts_with("Flag") && part.contains("\"HeightAbsolute\"") && part.contains("Value=\"1\""));
        let place = value(one, "Position").ok().filter(|_| is_absolute).and_then(|at| {
            let all: Vec<f32> = one[at.clone()].split(',').map(|n| n.trim().parse()).collect::<Result<_, _>>().ok()?;
            <[f32; 3]>::try_from(all).ok().map(|place| (at, place))
        });
        match place.map(|(at, [x, y, z])| (at, [x, y, z], under(x, y))) {
            Some((at, [_, _, z], up)) if up != 0.0 => {
                let last = at.start + one[at.clone()].rfind(',').unwrap_or(0) + 1;
                out.push_str(&one[..last]);
                out.push_str(&format!("{:.3}", z + up));
                out.push_str(&one[at.end..]);
            }
            _ => out.push_str(one),
        }
        rest = &rest[long..];
    }
    out.push_str(rest);
    out
}

/// `higher`: how much is added at a corner, in 1/256 of a cell; `shut`: whether the cell whose lower left corner is there is shut now, None as it was.
pub fn reshape(members: &mut [Member], higher: impl Fn(i32, i32) -> i32, shut: impl Fn(i32, i32) -> Option<bool>) -> Result<(), String> {
    let member = find(members, "t3SyncHeightMap")?;
    let [wide, high] = corners(member, b"SMAP", 64, 4)?;
    let places = move || (0..high).flat_map(move |y| (0..wide).map(move |x| (x, y)));
    for (corner, (x, y)) in member.bytes[64..].chunks_exact_mut(4).zip(places()) {
        let is = i32::from(i16::from_le_bytes([corner[0], corner[1]])) + higher(x, y);
        corner[..2].copy_from_slice(&(is.clamp(i16::MIN.into(), i16::MAX.into()) as i16).to_le_bytes());
    }

    let xml = find(members, "t3Terrain.xml")?;
    let mut text = std::str::from_utf8(&xml.bytes).map_err(|_| "t3Terrain.xml не читается")?.to_owned();
    let number = |text: &str, name: &str| -> Result<f32, String> { text[value(text, name)?].trim().parse().map_err(|_| format!("t3Terrain.xml: {name}")) };
    let (bias, scale) = (number(&text, "quantizeBias")?, number(&text, "quantizeScale")?);
    let member = find(members, "t3HeightMap")?;
    if corners(member, b"HMAP", 32, 6)? != [wide, high] {
        return Err("видимая и расчётная земля разной величины".to_owned());
    }
    let seen: Vec<[f32; 2]> = member.bytes[32..].chunks_exact(6).zip(places()).map(|(corner, (x, y))| {
        let part = |at| f32::from(half(corner, at)) * scale - bias;
        [part(0) + higher(x, y) as f32 / PARTS, part(2)]
    }).collect();
    let (low, top) = seen.iter().flatten().fold((f32::MAX, f32::MIN), |(low, top), h| (low.min(*h), top.max(*h)));
    // the file's own fineness while everything fits into it, else one that takes all of it
    let (bias, scale) = if low >= -bias && top <= f32::from(u16::MAX) * scale - bias { (bias, scale) } else { (0.01 - low, (top - low + 0.02) / f32::from(u16::MAX)) };
    for (corner, parts) in member.bytes[32..].chunks_exact_mut(6).zip(&seen) {
        let [a, b] = parts.map(|h| ((h + bias) / scale).round().clamp(0.0, u16::MAX.into()) as u16).map(u16::to_le_bytes);
        corner[..4].copy_from_slice(&[a, b].concat());
    }
    for (name, is) in [("quantizeBias", bias), ("quantizeScale", scale)] {
        let at = value(&text, name)?;
        text.replace_range(at, &format!("{is:e}"));
    }
    find(members, "t3Terrain.xml")?.bytes = text.into_bytes();

    if let Ok(objects) = find(members, "Objects") {
        objects.bytes = lift(std::str::from_utf8(&objects.bytes).map_err(|_| "Objects не читается")?, &higher).into_bytes();
    }

    mark(members, "CellAttribute_Pnp", [wide - 1, high - 1], shut)
}
/// One bit for each of a cell's eight triangles, behind the number of bits.
fn mark(members: &mut [Member], name: &str, [wide, high]: [i32; 2], is: impl Fn(i32, i32) -> Option<bool>) -> Result<(), String> {
    let member = find(members, name)?;
    let cells = (wide * high) as usize;
    if member.bytes.len() < 4 + cells {
        member.bytes.resize(4 + cells, 0);
        member.bytes[..4].copy_from_slice(&(cells as u32 * 8).to_le_bytes());
    }
    for y in 0..high {
        for x in 0..wide {
            if let Some(is) = is(x, y) {
                member.bytes[4 + (y * wide + x) as usize] = if is { 0xff } else { 0 };
            }
        }
    }
    Ok(())
}
/// What no one sees through: the cells `is_high` (a wood, a mountain; not water) that are shut with all around them. On the game's own maps a wood is
/// blind from its second cell on (`survey_bushes`: 71 to 99 of 100 cells there).
pub fn blind(members: &mut [Member], is_high: impl Fn(i32, i32) -> bool) -> Result<(), String> {
    let [wide, high] = corners(find(members, "t3SyncHeightMap")?, b"SMAP", 64, 4)?;
    let (wide, high) = (wide - 1, high - 1);
    let bytes = find(members, "CellAttribute_Pnp")?.bytes.clone();
    let shut = |x: i32, y: i32| !(0..wide).contains(&x) || !(0..high).contains(&y) || bytes.get(4 + (y * wide + x) as usize).is_some_and(|bits| *bits == 0xff);
    mark(members, "CellAttribute_Vbl", [wide, high], |x, y| Some(is_high(x, y) && (-1..=1).all(|i| (-1..=1).all(|j| shut(x + i, y + j)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arena, stormmap::TerrainDocument};
    use hots_game_data::Blob;

    fn read(members: &[Member]) -> (TerrainDocument, Vec<i16>, Vec<u8>) {
        let of = |name: &str| members.iter().find(|m| m.name == name).unwrap().bytes.clone();
        let sync = of("t3SyncHeightMap")[64..].chunks_exact(4).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        (TerrainDocument::parse(&Blob::from_vec(of("t3Terrain.xml")), &Blob::from_vec(of("t3HeightMap"))).unwrap(), sync, of("CellAttribute_Pnp"))
    }
    #[test]
    fn nothing_changed_is_the_same_file() {
        let (plain, mut same) = (arena::members(&Default::default()), arena::members(&Default::default()));
        reshape(&mut same, |_, _| 0, |_, _| None).unwrap();
        are_the_same(&plain, &same);
    }
    fn are_the_same(plain: &[Member], same: &[Member]) {
        for (a, b) in plain.iter().zip(same) {
            assert!(a.bytes == b.bytes || a.name == "t3Terrain.xml", "{}", a.name);
        }
    }
    #[test]
    fn what_stands_at_a_height_of_its_own_goes_with_the_ground() {
        let absolute = |z: &str| format!("<ObjectDoodad Id=\"1\" Position=\"10.500,20.000,{z}\" Type=\"A\">\r\n <Flag Index=\"HeightAbsolute\" Value=\"1\"/>\r\n</ObjectDoodad>\r\n");
        let other = "<ObjectUnit Id=\"2\" Position=\"10.500,20.000,0\"/>\r\n<ObjectDoodad Id=\"3\" Position=\"10.5,20,0\"><Flag Index=\"HeightAbsolute\" Value=\"0\"/></ObjectDoodad>";
        let slope = |x: i32, _: i32| if x > 10 { 512 } else { 256 };
        let of = |z: &str| format!("<PlacedObjects>{}{other}</PlacedObjects>", absolute(z));
        assert_eq!(lift(&of("8.100"), &slope), of("9.600"));
        assert_eq!(lift(&of("8.100"), &|_, _| 0), of("8.100"));
        // the river's own: every one of them follows, nothing else changes
        let mut river = crate::arena_river::members(&Default::default());
        let text = |members: &[Member]| String::from_utf8(members.iter().find(|m| m.name == "Objects").unwrap().bytes.clone()).unwrap();
        let was = text(&river);
        // made once: it takes long without optimization
        let mut same: Vec<Member> = river.iter().map(|m| Member { name: m.name.clone(), bytes: m.bytes.clone() }).collect();
        reshape(&mut same, |_, _| 0, |_, _| None).unwrap();
        are_the_same(&river, &same);
        reshape(&mut river, |_, _| 256, |_, _| None).unwrap();
        let heights = |text: &str| text.lines().filter(|l| l.contains("<ObjectDoodad")).map(|l| l[value(l, "Position").unwrap()].rsplit(',').next().unwrap().parse::<f32>().unwrap()).collect::<Vec<_>>();
        let (is, was) = (heights(&text(&river)), heights(&was));
        assert!(!is.is_empty() && is.len() == was.len() && is.iter().zip(&was).all(|(is, was)| (is - was - 1.0).abs() < 0.0011));
    }
    #[test]
    fn a_wood_is_blind_from_its_second_cell_on_and_water_is_not() {
        let mut members = arena::members(&Default::default());
        // a wood of five by five in the open and as much water beside it
        let within = |x: i32, y: i32, left: i32, by: i32| (left + by..left + 5 - by).contains(&x) && (90 + by..95 - by).contains(&y);
        reshape(&mut members, |_, _| 0, |x, y| (80..110).contains(&x).then_some(within(x, y, 85, 0) || within(x, y, 95, 0))).unwrap();
        blind(&mut members, |x, _| x < 92).unwrap();
        let wide = read(&members).0.width as i32 - 1;
        let sight = &members.iter().find(|m| m.name == "CellAttribute_Vbl").unwrap().bytes[4..];
        for (x, y) in (81..109).flat_map(|x| (80..105).map(move |y| (x, y))) {
            assert_eq!(sight[(y * wide + x) as usize] == 0xff, within(x, y, 85, 1), "{x} {y}");
        }
    }
    #[test]
    fn what_is_seen_and_what_is_reckoned_with_are_one_ground() {
        // 4 above the arena's 8 and 12 below it: that does not fit into the arena's own fineness
        for (up, down) in [(4 * 256, -256), (4 * 256, -12 * 256)] {
            let mut members = arena::members(&Default::default());
            let higher = |x: i32, y: i32| if x > 100 { up } else if x < 60 && y > 80 { down } else { 0 };
            reshape(&mut members, higher, |x, y| [Some(true), Some(false), None][((x + y) % 3) as usize]).unwrap();
            let (seen, sync, pass) = read(&members);
            let (_, _, was) = read(&arena::members(&Default::default()));
            let wide = seen.width as i32;
            for (k, height) in seen.heights.iter().enumerate() {
                let (x, y) = (k as i32 % wide, k as i32 / wide);
                assert_eq!(i32::from(sync[k]), 8 * 256 + higher(x, y));
                assert!((height - f32::from(sync[k]) / 256.0).abs() < 0.002, "{x} {y}: {height}");
            }
            for (k, (is, was)) in pass[4..].iter().zip(&was[4..]).enumerate() {
                let sum = k as i32 % (wide - 1) + k as i32 / (wide - 1);
                assert_eq!(*is, [0xff, 0, *was][(sum % 3) as usize]);
            }
        }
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
