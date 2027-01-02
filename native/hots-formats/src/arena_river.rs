//! The second map of our own: a square of two countries with a river between them, after a picture the user gave (a map of another
//! game seen from the south). The layout is drawn from that picture; the ground, the trees, the stones, the water and the buildings are the installed
//! game's own and only referred to by name, none of it lies in the map. Nothing is taken out of the game's maps.
//!
//! What each member holds was read out of the game's readers and compared with its own maps; the sources stand at the functions.
use crate::arena::{document_header, document_info, header, map_info, FOR_THE_EDITOR, NUMBERS, PICTURE};
use crate::own_units::SCRIPT;
use crate::scene_script::SCRIPT as SCENE;
use crate::mpq_write::Member;
use std::fmt::Write;

/// Cells, a multiple of 8 (the masks' and the texture sets' blocks), and the part of it one can walk on: left, bottom, right, top.
pub const SIZE: [u32; 2] = [240, 240];
pub const SQUARE: [u32; 4] = [30, 30, 210, 210];
const HEIGHT: f32 = 8.0; // the standard height of the game's own maps
const MASK: u32 = 8; // points of the masks to a cell

pub struct River {
    /// Instead of the land: rows of these things on flat ground (name, how many variations, size), to look at them.
    pub zoo: Vec<(String, u32, f32)>,
    /// What the start file asks for, see `arena::NUMBERS`.
    pub numbers: [u32; 2],
}
impl Default for River {
    fn default() -> Self { River { zoo: Vec::new(), numbers: NUMBERS } }
}

type P = [f32; 2];
/// A place of the picture laid flat: thousandths of the ground's side from its north-west corner.
fn at(x: f32, y: f32) -> P {
    [SQUARE[0] as f32 + x * (SQUARE[2] - SQUARE[0]) as f32 / 1000.0, SQUARE[3] as f32 - y * (SQUARE[3] - SQUARE[1]) as f32 / 1000.0]
}

#[path = "arena_river/layout.rs"]
mod layout;
#[path = "arena_river/things.rs"]
mod things;
use layout::{Land, Zone};

/// The members of the map, in the order they go into the archive.
pub fn members(river: &River) -> Vec<Member> {
    let member = |name: &str, bytes: Vec<u8>| Member { name: name.into(), bytes };
    let text = |s: &str| [b"\xef\xbb\xbf", s.as_bytes()].concat();
    let land = Land::new(!river.zoo.is_empty());
    let things = if river.zoo.is_empty() { things::grow(&land) } else { things::rows(&river.zoo) };
    vec![
        member("DocumentHeader", document_header(river.numbers, &[])),
        member("DocumentInfo", document_info(&[]).into_bytes()),
        member("ComponentList.StormComponents", COMPONENTS.as_bytes().to_vec()),
        member("MapInfo", map_info(SETS[0].0, SIZE, SQUARE, HEIGHT)),
        member("MapScript.galaxy", things::script(&land).into_bytes()),
        member("Objects", things::objects(&land, &things).into_bytes()),
        member("Regions", things::regions(&land).into_bytes()),
        member("t3Terrain.xml", terrain(&land).into_bytes()),
        member("t3HeightMap", height_map(&land)),
        member("t3SyncHeightMap", sync_height_map(&land)),
        member("t3SyncCliffLevel", cells(b"CLIF", 0x64, |_, _| 0x40u16.to_le_bytes())),
        member("t3CellFlags", cell_flags()),
        member("t3SyncTextureInfo", texture_info(&land)),
        member("t3TextureMasks", masks(&land)),
        member("t3VertCol", brightness(&land)),
        member("t3Water", water(&land)),
        member("t3FluffDoodad", header(b"DLFT", 0x67, &[0; 5])),
        member("t3HardTile", header(b"HRDT", 0x66, &[0; 5])),
        member("CellAttribute_Pnp", attribute(|x, y| land.blocked([x, y]))),
        member("CellAttribute_Pcl", attribute(|_, _| false)),
        member("CellAttribute_Vbl", attribute(|x, y| land.blind([x.floor() + 0.5, y.floor() + 0.5]))),
        member("CellAttribute_Vur", attribute(|_, _| false)),
        member("Base.StormData\\GameData\\TerrainData.xml", terrain_data().into_bytes()),
        member("Base.StormData\\GameData\\TerrainTexData.xml", terrain_textures().into_bytes()),
        member("Base.StormData\\GameData\\LightData.xml", LIGHT.as_bytes().to_vec()),
        member("Base.StormData\\GameData\\WaterData.xml", WATER.as_bytes().to_vec()),
        member("Base.StormData\\GameData\\ModelData.xml", things::models(&things).into_bytes()),
        member("Base.StormData\\GameData\\ActorData.xml", things::actors(&things).into_bytes()),
        member(PICTURE, picture(&land)),
        member("ruRU.StormData\\LocalizedData\\GameStrings.txt", text("DocInfo/Name=Река\r\n")),
        member("enUS.StormData\\LocalizedData\\GameStrings.txt", text("DocInfo/Name=River\r\n")),
    ]
}

/// As in `arena`, and the map's own catalogs (`gada`, as in the game's maps that carry some).
const COMPONENTS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Components>
    <DataComponent Type="gada">GameData</DataComponent>
    <DataComponent Type="info">DocumentInfo</DataComponent>
    <DataComponent Type="mapi">MapInfo</DataComponent>
    <DataComponent Type="terr">t3Terrain.xml</DataComponent>
    <DataComponent Type="plob">Objects</DataComponent>
    <DataComponent Type="regi">Regions</DataComponent>
    <DataComponent Type="text" Locale="ruRU">GameText</DataComponent>
    <DataComponent Type="text" Locale="enUS">GameText</DataComponent>
</Components>
"#;

/// Two sets of eight ground textures (files of the installed game, `Assets\Textures\storm_NAME.dds`), one a country. The last three are the same in both, so
/// that nothing is seen where they meet: the set goes by blocks of eight by eight cells (`blockTextureSetList`), and the border runs in the river and the hills.
const SETS: [(&str, [&str; 8]); 2] = [
    ("TankRiverLiving", ["hanamura_8", "castleworld_7", "egypt_4", "hvh2_07", "alterac_5", "docks_2", "docks_5", "egypt_1"]),
    ("TankRiverDead", ["braxis_7", "zion_16", "zion_14", "hvh2_09", "braxis_6", "docks_2", "docks_5", "egypt_1"]),
];
fn texture_name(file: &str) -> String { format!("TankRiver_{file}") }
pub(crate) const FLOOR: usize = 0;
pub(crate) const UNDER_TREES: usize = 1;
pub(crate) const PATH: usize = 2;
pub(crate) const SLABS: usize = 3;
pub(crate) const BASE: usize = 4;
pub(crate) const ROCK: usize = 5;
pub(crate) const BED: usize = 6;
pub(crate) const FORD: usize = 7;

/// `CTerrain` with the fields the game's own maps give theirs; what isn't given comes from the installed catalog's default.
fn terrain_data() -> String {
    let one = |(name, textures): &(&str, [&str; 8])| {
        let blend: String = textures.iter().map(|t| format!("        <BlendTextures value=\"{}\"/>\r\n", texture_name(t))).collect();
        format!(
            "    <CTerrain id=\"{name}\">\r\n        <EditorCategories value=\"Climate:SpacePlatform\"/>\r\n        <Lighting value=\"TankRiver\"/>\r\n        \
             <Camera value=\"BlizzardAllStars\"/>\r\n        <MinimapBackgroundColor value=\"255,0,0,0\"/>\r\n{blend}        <HeightMapEnabled value=\"1\"/>\r\n    \
             </CTerrain>\r\n"
        )
    };
    catalog(SETS.iter().map(one).collect())
}
/// `CTerrainTex` as in the game's: the picture and the bumps, whose file ends in `normal`.
fn terrain_textures() -> String {
    let mut all: Vec<&str> = SETS.iter().flat_map(|s| s.1).collect();
    all.sort();
    all.dedup();
    let one = |file: &&str| {
        format!(
            "    <CTerrainTex id=\"{}\">\r\n        <Texture value=\"Assets\\Textures\\storm_{file}.dds\"/>\r\n        \
             <Normalmap value=\"Assets\\Textures\\storm_{file}normal.dds\"/>\r\n    </CTerrainTex>\r\n",
            texture_name(file)
        )
    };
    catalog(all.iter().map(one).collect())
}
pub(crate) fn catalog(entries: String) -> String { format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Catalog>\r\n{entries}</Catalog>\r\n") }

/// The day over the land: the fields of the installed `StormKingsCrestALL`, with a plainer and lighter colour of the shade.
const LIGHT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Catalog>
    <CLight id="TankRiver" parent="default">
        <ToDInfoArray index="0" Id="TankRiver" OperatorHDR="4" Colorize="1">
            <AmbientColor X="0.470000" Y="0.440000" Z="0.560000"/>
            <Param index="HDRExposure" value="1.900000"/>
            <Param index="HDRBloomThreshold" value="0.900000"/>
            <Param index="HDRWhitePoint" value="1.850000"/>
            <Param index="TerrainSpecularExp" value="73.000000"/>
            <Param index="CreepSpecularExp" value="30.000000"/>
            <Param index="CreepHDRSpecMultiplier" value="3.000000"/>
            <Param index="ColorizationInputHigh" value="0.975000"/>
            <Param index="ColorizationBlend" value="0.000000"/>
            <DirectionalLight index="Key" SpecColorMultiplier="1.000000">
                <Color X="1.000000" Y="0.960000" Z="0.820000"/>
                <SpecularColor X="0.956863" Y="0.956863"/>
                <Direction X="0.528298" Y="0.257668" Z="-0.809017"/>
            </DirectionalLight>
            <DirectionalLight index="Fill" ColorMultiplier="0.257000">
                <Color X="0.423529" Y="0.525490" Z="0.400000"/>
                <Direction X="-0.836095" Y="0.266028" Z="-0.479764"/>
            </DirectionalLight>
            <DirectionalLight index="Back" ColorMultiplier="0.300000">
                <Color X="1.000000" Y="1.000000" Z="0.850000"/>
                <Direction X="0.505378" Y="-0.555403" Z="-0.660395"/>
            </DirectionalLight>
        </ToDInfoArray>
    </CLight>
</Catalog>
"#;

/// The river's surface. The numbers are ours, the fields and their ranges those of the installed `CWater` entries.
pub(crate) const WATER_AT: f32 = 7.3;
const WATER_NAME: &str = "TankRiver";
const WATER: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Catalog>
    <CWater id="TankRiver">
        <State index="0">
            <Name value="[Default]"/>
            <Height value="7.300000"/>
            <Color value="0.010000,0.230000,0.220000,0.550000"/>
            <ColorFallOff value="0.200000"/>
            <CausticsFallOff value="0.058000"/>
            <Specularity value="80.000000"/>
            <SpecularScaler value="0.250000"/>
            <UvRate value="0.000292,0.000956,0.000000,0.000000"/>
            <UvRotate value="2.729171"/>
            <MeshRoughness value="0.201000"/>
            <TextureRoughness value="0.712000"/>
            <ReflectionDistortion value="0.006000"/>
            <RefractionDistortion value="0.006000"/>
            <MinReflection value="0.020000"/>
            <ReflectivityPower value="4.000000"/>
        </State>
        <BeachShoreline value="Storm_Shoreline_WavesBeach"/>
        <CliffShoreline value="Storm_Shoreline_WavesBeach"/>
        <ReflectionCubeMap value="Assets\Textures\Reflection_BelShir.dds"/>
    </CWater>
</Catalog>
"#;
/// `t3Water` (the reader is 0x11ec090, version 0x6e): the word at 8 is the number of regions, the one at 12 of the waters the file itself carries (none, as in the
/// game's maps); a region is the water's name in 40 bytes and its rectangle, in cells, by eights.
fn water(land: &Land) -> Vec<u8> {
    let mut rows: Vec<[u32; 4]> = Vec::new();
    for by in 0..SIZE[1] / 8 {
        let wet = |bx: u32| (0..=16).any(|i| (0..=16).any(|j| land.height([(bx * 8) as f32 + i as f32 / 2.0, (by * 8) as f32 + j as f32 / 2.0]) < WATER_AT));
        let mut bx = 0;
        while bx < SIZE[0] / 8 {
            let from = bx;
            while bx < SIZE[0] / 8 && wet(bx) { bx += 1 }
            if bx > from {
                // The row below ended as wide: one rectangle.
                match rows.iter_mut().find(|r| [r[0], r[2], r[3]] == [from * 8, bx * 8, by * 8]) {
                    Some(r) => r[3] += 8,
                    None => rows.push([from * 8, by * 8, bx * 8, by * 8 + 8]),
                }
            }
            bx += 1;
        }
    }
    let mut out = header(b"WATR", 0x6e, &[rows.len() as u32, 0, 0, 0, 0, 0]);
    for r in rows {
        let mut name = [0u8; 40];
        name[..WATER_NAME.len()].copy_from_slice(WATER_NAME.as_bytes());
        out.extend(name);
        r.iter().for_each(|v| out.extend((*v as f32).to_le_bytes()));
    }
    out
}

/// One value for every cell, behind the map's size and four words of 0.
fn cells<const N: usize>(magic: &[u8; 4], version: u32, each: impl Fn(u32, u32) -> [u8; N]) -> Vec<u8> {
    let mut out = header(magic, version, &[SIZE[0], SIZE[1], 0, 0, 0, 0]);
    (0..SIZE[1]).for_each(|y| (0..SIZE[0]).for_each(|x| out.extend(each(x, y))));
    out
}
fn cell_flags() -> Vec<u8> {
    let mut out = header(b"LFCT", 0x66, &[0, 0, 0, 0, SIZE[0], SIZE[1]]);
    out.resize(32 + (SIZE[0] * SIZE[1]) as usize, 0);
    out
}
/// The middles of a cell's eight triangles, from the lowest bit up. Told from the game's own maps: in a cell half inside, the bits 0x33 are set when the blocked
/// side is at the left, 0xcc at the right, 0x0f above, 0xf0 below, 0x2b, 0x8e, 0x71 and 0xd4 for the four corners (Dragon Shire 344 such cells, Cursed Hollow 360).
const TRIANGLES: [P; 8] =
    [[0.167, 0.667], [0.333, 0.833], [0.833, 0.667], [0.667, 0.833], [0.333, 0.167], [0.167, 0.333], [0.667, 0.167], [0.833, 0.333]];
fn attribute(set: impl Fn(f32, f32) -> bool) -> Vec<u8> {
    let mut out = (SIZE[0] * SIZE[1] * 8).to_le_bytes().to_vec();
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            out.push(TRIANGLES.iter().enumerate().map(|(i, [dx, dy])| u8::from(set(x as f32 + dx, y as f32 + dy)) << i).sum());
        }
    }
    out
}

/// A vertex is `(a * scale - bias) + (b * scale - bias)` high, then 1: there is ground here (0x11ea1a0). The first is the flat ground's height, the second what the
/// hills and the river add; with these two numbers either goes from -8 to 24.
const SCALE: f32 = 1.0 / 2048.0;
const BIAS: f32 = 8.0;
fn vertices() -> impl Iterator<Item = P> { (0..=SIZE[1]).flat_map(|y| (0..=SIZE[0]).map(move |x| [x as f32, y as f32])) }
fn height_map(land: &Land) -> Vec<u8> {
    let mut out = header(b"HMAP", 0x65, &[SIZE[0] + 1, SIZE[1] + 1, 0, 0, 0, 0]);
    for p in vertices() {
        let part = |v: f32| ((v + BIAS) / SCALE).round() as u16;
        out.extend([part(HEIGHT), part(land.height(p) - HEIGHT), 1].map(u16::to_le_bytes).concat());
    }
    out
}
/// The height the simulation goes by, in 1/256, and the cliff's level, 1 as everywhere on the game's flat ground.
fn sync_height_map(land: &Land) -> Vec<u8> {
    let mut out = header(b"SMAP", 0x66, &[SIZE[0] + 1, SIZE[1] + 1, 0, 0, 0, 0x1000, 0x1000, 0x1000, 0, 0, 0, 0, 0, 0]);
    vertices().for_each(|p| out.extend([(land.height(p) * 256.0).round() as i16, 1].map(i16::to_le_bytes).concat()));
    out
}

/// The set of a block, by its middle.
fn set_of(land: &Land, x: u32, y: u32) -> usize { usize::from(land.dead([(x / 8 * 8 + 4) as f32, (y / 8 * 8 + 4) as f32])) }
/// `t3SyncTextureInfo` (0xb4cc60): the size, how many sets, their names, then for each cell its strongest layer and its set.
fn texture_info(land: &Land) -> Vec<u8> {
    let mut out = header(b"RTXT", 0x65, &[SIZE[0], SIZE[1], SETS.len() as u32]);
    SETS.iter().flat_map(|s| s.1).for_each(|t| { out.extend(texture_name(t).as_bytes()); out.push(0) });
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let w = land.ground([x as f32 + 0.5, y as f32 + 0.5]);
            let most = (0..8).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap() as u32;
            out.extend([most, set_of(land, x, y) as u32].map(u32::to_le_bytes).concat());
        }
    }
    out
}
/// Eight layers of four bits a point, each in blocks of 64 by 64. The eight of a point make 15 together, in every point of the game's own maps looked at.
fn masks(land: &Land) -> Vec<u8> {
    let [w, h] = SIZE.map(|n| n * MASK);
    let mut out = header(b"MASK", 0x66, &[0, w, h]);
    out.resize(64, 0);
    let all: Vec<[u8; 8]> = (0..w * h)
        .map(|i| {
            let share = land.ground([((i % w) as f32 + 0.5) / MASK as f32, ((i / w) as f32 + 0.5) / MASK as f32]).map(|v| v * 15.0);
            let mut part = share.map(|v| v as u8);
            while part.iter().sum::<u8>() < 15 {
                let most = (0..8).max_by(|a, b| (share[*a] - part[*a] as f32).total_cmp(&(share[*b] - part[*b] as f32))).unwrap();
                part[most] += 1;
            }
            part
        })
        .collect();
    for layer in 0..8 {
        for block in 0..(w / 64) * (h / 64) {
            let (bx, by) = (block % (w / 64) * 64, block / (w / 64) * 64);
            for y in 0..64 {
                for x in 0..32 {
                    let at = |x: u32| all[((by + y) * w + bx + x) as usize][layer];
                    out.push(at(x * 2) << 4 | at(x * 2 + 1));
                }
            }
        }
    }
    out
}
/// `t3VertCol` (0x11eba20, version 0x68): how bright the ground is at every vertex, baked. Behind 32 bytes one record for each four by four cells of the ground: 0, 1,
/// the rectangle, two words of 0, the number of vertices (five by five) and a byte for each, 255 being untouched.
fn brightness(land: &Land) -> Vec<u8> {
    let [w, h] = SIZE.map(|n| n / 4);
    let mut out = header(b"VTCL", 0x68, &[w * h, 0, 0, 0, 0, 0]);
    for by in 0..h {
        for bx in 0..w {
            let [x, y] = [bx * 4, by * 4];
            out.extend([0u32, 1].map(u32::to_le_bytes).concat());
            out.extend([x, y, x + 4, y + 4].map(|v| (v as f32).to_le_bytes()).concat());
            out.extend([0u32, 0, 25].map(u32::to_le_bytes).concat());
            (0..25).for_each(|i| out.push((land.light([(x + i % 5) as f32, (y + i / 5) as f32]) * 255.0) as u8));
        }
    }
    out
}

fn terrain(land: &Land) -> String {
    let [w, h] = SIZE;
    let list = |name: &str, one: &str, count: usize, value: &dyn Fn(usize) -> String| {
        let all: String = (0..count).map(|i| format!("            <{one} i=\"{i}\" {}/>\r\n", value(i))).collect();
        format!("        <{name} num=\"{count}\">\r\n{all}        </{name}>\r\n")
    };
    let sets = list("textureSetList", "textureSet", 8, &|i| format!("name=\"{}\"", SETS.get(i).map_or("", |s| s.0)));
    let textures = list("textureList", "texture", 64, &|i| format!("name=\"{}\"", SETS.get(i / 8).map_or(String::new(), |s| texture_name(s.1[i % 8]))));
    let blocks = list("blockTextureSetList", "blockTextureSet", (w / 8 * (h / 8)) as usize, &|i| {
        format!("tileSet=\"{}\"", set_of(land, i as u32 % (w / 8) * 8, i as u32 / (w / 8) * 8))
    });
    // One cliff cell for two by two of the ground's. None is taken, but without the list the engine welds a ground of no cells for ever (0x1196b40).
    let cliffs = format!("        <cliffCellList num=\"{}\" numOccupied=\"0\">\r\n        </cliffCellList>\r\n", w / 2 * (h / 2));
    format!(
        "<?xml version=\"1.0\" encoding=\"us-ascii\"?>\r\n<terrain version=\"114\">\r\n    <heightMap tileSet=\"{}\" \
         uvtiling=\"{:.6} {:.6} 0.000000 0.000000 \" dim=\"{} {} \" offset=\"0.000000 0.000000 0.000000 \" \
         scale=\"1.000000e+00 1.000000e+00 1.000000e+00 \">\r\n        <vertData quantizeBias=\"{BIAS:e}\" quantizeScale=\"{SCALE:e}\" \
         standardHeight=\"{HEIGHT:e}\" name=\"t3HeightMap\"/>\r\n        <masks name=\"t3TextureMasks\"/>\r\n{sets}{textures}{blocks}{cliffs}    \
         </heightMap>\r\n</terrain>\r\n",
        SETS[0].0,
        w as f32 * 3.0 / 32.0, // 24 for the game's 256 cells, 23.25 for 248, 20.25 for 216
        h as f32 * 3.0 / 32.0,
        w + 1,
        h + 1
    )
}

/// The minimap: the same land, seen from above in plain colours.
fn picture(land: &Land) -> Vec<u8> {
    const PIXELS: u32 = crate::arena::PIXELS as u32;
    let [w, h] = SIZE.map(|n| n * PIXELS);
    let mut out = b"DDS ".to_vec();
    let mut head = [0u32; 31];
    (head[0], head[1], head[2], head[3], head[4], head[6]) = (124, 0x100f, h, w, w * 4, 1);
    (head[18], head[19], head[21]) = (32, 0x41, 32);
    (head[22], head[23], head[24], head[25], head[26]) = (0xff0000, 0xff00, 0xff, 0xff000000, 0x1000);
    head.iter().for_each(|v| out.extend(v.to_le_bytes()));
    for y in 0..h {
        for x in 0..w {
            let p = [(x as f32 + 0.5) / PIXELS as f32, SIZE[1] as f32 - (y as f32 + 0.5) / PIXELS as f32];
            let dead = land.dead(p);
            let [r, g, b]: [u8; 3] = match (land.zone(p), dead) {
                (Zone::Water, _) => [38, 98, 104],
                (Zone::Outside, false) => [30, 34, 26],
                (Zone::Outside, true) => [34, 20, 22],
                (Zone::Base, false) => [92, 128, 120],
                (Zone::Base, true) => [150, 70, 70],
                (Zone::Road, false) => [190, 164, 104],
                (Zone::Road, true) => [116, 92, 84],
                (Zone::Forest, false) => [50, 74, 36],
                (Zone::Forest, true) => [64, 38, 38],
                (Zone::Open, false) => [104, 130, 56],
                (Zone::Open, true) => [122, 78, 74],
            };
            out.extend([b, g, r, 255]);
        }
    }
    out
}

#[cfg(test)]
#[path = "arena_river/tests.rs"]
mod tests;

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
