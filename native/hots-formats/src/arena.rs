//! Our own test arena as a `.stormmap`: made here from nothing, only naming what the installed game has (its terrain set, its units, its script
//! libraries). A flat square with a grid of lines ten units apart, a base at each side and one lane between them, no towns, no camps, no
//! countdown and no texts.
//!
//! How the members are laid out: the engine's loaders (`MapInfo` 0x6d16e0, 0x6cf410, 0x6d04b0, 0x6d07a0, 0x6d01f0, its number 0x6cea70;
//! `DocumentHeader` 0x7bdbf0; `t3SyncHeightMap` 0x9a53b0) and our readers of them in `stormmap.rs`.
use crate::mpq_write::Member;
use crate::own_units::{self, winter, SCRIPT};
use crate::scene_script::SCRIPT as SCENE;
use std::fmt::Write;

/// The names of the eight ground textures of a terrain set (`CTerrain` of the installed game's TerrainData.xml, its `BlendTextures` in order).
pub struct Ground {
    pub set: String,
    pub textures: [String; 8],
}
pub fn gardens() -> Ground {
    Ground { set: "StormKingsCrestGardens".into(), textures: std::array::from_fn(|k| format!("StormCastleWorld{}", k + 1)) }
}
/// Where the two sides begin, the blue one's first, and the ways of the troops from its core to the other's; the first is the upper one.
#[derive(Clone, Debug, PartialEq)]
pub struct Sides {
    pub cores: [[f32; 2]; 2],
    pub starts: [[f32; 2]; 2],
    pub lanes: Vec<Vec<[f32; 2]>>,
}

pub struct Arena {
    pub ground: Ground,
    /// Which of the ground's textures: the floor, the lines, what lies around the square, the two bases.
    pub floor: u8,
    pub lines: u8,
    pub around: u8,
    pub base: u8,
    /// Stripes of all eight textures instead, to choose from.
    pub samples: bool,
    /// The map in cells of the terrain (one world unit each), and the square one can walk in: left, bottom, right, top. With `sides` it is a
    /// map of the user's own: no lines and no bases are drawn on it.
    pub size: [u32; 2],
    pub square: [u32; 4],
    pub sides: Option<Sides>,
    /// The two numbers of `DocumentHeader`; the lobby of a start file names the same (`m_mapFileSyncChecksum`).
    pub numbers: [u32; 2],
    /// The sets of data of the game's own battlegrounds it stands on besides what all maps have, by the names of their files.
    pub packs: Vec<String>,
    /// Definitions its own data has besides ours: actors, models, footprints, each as they stand in a catalog of the game (hots-map-catalog, loan.rs).
    pub lent: [String; 3],
}
/// Those of the start file the client has (native/hots-native-app/engine/start_98785.StormReplay).
pub const NUMBERS: [u32; 2] = [3185272335, 1772076295];
impl Default for Arena {
    fn default() -> Self { Self { ground: gardens(), floor: 0, lines: 1, around: 2, base: 3, samples: false, size: SIZE, square: SQUARE, sides: None, numbers: NUMBERS, packs: Vec::new(), lent: Default::default() } }
}

/// The map in cells of the terrain (one world unit each), and the square one can walk in. So much ground lies around it that a screen of
/// 21:9 sees no end of it from a base (3440 by 1440 with the game's camera: about 50 units to the side at its upper edge).
const SIZE: [u32; 2] = [192, 160];
const SQUARE: [u32; 4] = [46, 46, 146, 114];
/// How far from the square's short sides a base reaches.
const BASE: u32 = 20;
const HEIGHT: f32 = 8.0; // the standard height of the game's own maps
const LINE: u32 = 10;
/// Pixels of a mask to a cell.
const MASK: u32 = 8;

const ORDER: u8 = 11; // libCore_gv_cOMPUTER_TeamOrder
const CHAOS: u8 = 12; // libCore_gv_cOMPUTER_TeamChaos
const ORDER_CORE: u32 = 101;
const CHAOS_CORE: u32 = 102;
const ORDER_BASE: u32 = 1;
const CHAOS_BASE: u32 = 2;
/// The ids of the players' start points; `MapInfo` gives each player theirs.
const START: u32 = 3;

/// All members of the arena's archive.
pub fn members(arena: &Arena) -> Vec<Member> {
    let member = |name: &str, bytes: Vec<u8>| Member { name: name.into(), bytes };
    let text = |s: &str| [b"\xef\xbb\xbf", s.as_bytes()].concat();
    let mut all = vec![
        member("DocumentHeader", document_header(arena.numbers, &arena.packs)),
        member("DocumentInfo", document_info(&arena.packs).into_bytes()),
        member("ComponentList.StormComponents", COMPONENTS.as_bytes().to_vec()),
        member("MapInfo", map_info(&arena.ground.set, arena.size, arena.square, HEIGHT)),
        member("MapScript.galaxy", script(&arena.sides(), &arena.packs).into_bytes()),
        member("Objects", objects(arena.square, &arena.sides()).into_bytes()),
        member("Regions", regions(arena.square, &arena.sides(), arena.sides.is_none()).into_bytes()),
        member("t3Terrain.xml", terrain(arena).into_bytes()),
        member("t3HeightMap", height_map(arena.size)),
        member("t3SyncHeightMap", sync_height_map(arena.size)),
        member("t3SyncCliffLevel", cells(arena.size, b"CLIF", 0x64, 2, &0x40u16.to_le_bytes())),
        member("t3CellFlags", cell_flags(arena.size)),
        member("t3SyncTextureInfo", texture_info(arena)),
        member("t3TextureMasks", masks(arena)),
        member("t3Water", header(b"WATR", 0x6e, &[0; 6])),
        member("t3FluffDoodad", header(b"DLFT", 0x67, &[0; 5])),
        member("t3HardTile", header(b"HRDT", 0x66, &[0; 5])),
        member("CellAttribute_Pnp", attribute(arena.size, |x, y| !arena.is_inside(x, y))),
        member("CellAttribute_Pcl", attribute(arena.size, |_, _| false)),
        member("CellAttribute_Vbl", attribute(arena.size, |_, _| false)),
        member("CellAttribute_Vur", attribute(arena.size, |_, _| false)),
        member(PICTURE, picture(arena)),
        member("Base.StormData\\GameData\\FootprintData.xml", catalog(&arena.lent[2])),
        member("ruRU.StormData\\LocalizedData\\GameStrings.txt", text(&format!("DocInfo/Name=Арена\r\n{}", own_units::names(true)))),
        member("enUS.StormData\\LocalizedData\\GameStrings.txt", text(&format!("DocInfo/Name=Arena\r\n{}", own_units::names(false)))),
    ];
    let winter_land = arena.ground.set.eq_ignore_ascii_case("StormKingsCrestWinterRavenCourt");
    // The town's own buildings on this ground: a set in the shape of the game's own mods beside the program (`tools/frostcrown` makes it).
    let frost = if winter_land { frost_crown() } else { Vec::new() };
    let set = winter::Set::of(&frost);
    all.extend(frost.into_iter().filter(|m| m.name.starts_with("Base.StormAssets\\")));
    let mut catalogs = own_units::catalogs_for(set.rows("ModelData"));
    for (name, own) in &mut catalogs {
        *own = match *name {
            "UnitData" => format!("{WALLS}{own}"),
            "ActorData" => format!("{}{own}{}", actors(&arena.packs), arena.lent[0]),
            "ModelData" => format!("{own}{}", arena.lent[1]),
            _ => std::mem::take(own),
        };
    }
    let mut catalogs: Vec<(String, String)> = catalogs.into_iter().map(|(name, own)| (name.to_owned(), own)).collect();
    set.merge(&mut catalogs);
    all.extend(catalogs.into_iter().map(|(name, own)| member(&format!("Base.StormData\\GameData\\{name}.xml"), catalog(&own))));
    for strings in all.iter_mut().filter(|m| m.name.ends_with("GameStrings.txt")) {
        strings.bytes.extend(set.strings(&strings.name));
    }
    all
}

/// The files of the set `FrostCrown.StormMod` by their names in a map; none where the set is not there, and then the towns stay the game's.
fn frost_crown() -> Vec<Member> {
    fn walk(root: &std::path::Path, at: &std::path::Path, out: &mut Vec<Member>) {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let (Ok(name), Ok(bytes)) = (path.strip_prefix(root), std::fs::read(&path)) {
                out.push(Member { name: name.to_string_lossy().replace('/', "\\"), bytes });
            }
        }
    }
    let Some(root) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("FrostCrown.StormMod"))) else { return Vec::new() };
    let mut out = Vec::new();
    for part in ["Base.StormAssets", "Base.StormData", "ruRU.StormData", "enUS.StormData"] {
        walk(&root, &root.join(part), &mut out);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Without an actor of its own the engine shows a unit as a white ball: these are the game's own blockers' (`StormStartGamePathingBlocker`).
const UNSEEN: &str = r#"    <CActorUnit id="TankFieldWall1" parent="PathingBlocker" unitName="TankFieldWall1"/>
    <CActorUnit id="TankFieldWall4" parent="PathingBlocker" unitName="TankFieldWall4"/>
    <CActorUnit id="TankFieldShrub1" parent="PathingBlocker" unitName="TankFieldShrub1"/>
    <CActorUnit id="TankFieldShrub2" parent="PathingBlocker" unitName="TankFieldShrub2"/>
    <CActorUnit id="TankFieldShrub4" parent="PathingBlocker" unitName="TankFieldShrub4"/>
"#;
fn catalog(all: &str) -> Vec<u8> {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Catalog>\n{all}</Catalog>\n").into_bytes()
}
/// The belts of the game lie unseen under a floor made for its own map alone (`Model` is `Invisible`); what they show in Blizzard's own editor
/// (`EditorModel`), a strip of three by three cells that runs, is theirs here.
fn actors(packs: &[String]) -> String {
    let belts: String = ["East", "West", "North", "South", "NorthEast", "SouthEast", "SouthWest"].iter().filter(|_| packs.iter().any(|pack| pack == "conveyorbelts"))
        .map(|way| format!("    <CActorUnit id=\"ConveyorBelt3x3{way}\">\n        <Model value=\"ConveyorBelt\"/>\n    </CActorUnit>\n")).collect();
    format!("{UNSEEN}{belts}")
}
/// What bars the way under the decorations of a map of ours: as the game's own `StormGameStartPathingBlocker`, on one cell and on four by four.
/// And what hides who stands in it: the footprints the loader of the game's maps gives its tall grass (`CActorDoodad.Footprint`), which a decoration
/// made in the middle of a match does not get.
const WALLS: &str = r#"    <CUnit id="TankFieldWall1" parent="StormGameStartPathingBlocker">
        <Radius value="0.5"/>
        <Footprint value="Footprint1x1"/>
        <PlacementFootprint value="Footprint1x1"/>
    </CUnit>
    <CUnit id="TankFieldWall4" parent="StormGameStartPathingBlocker">
        <Radius value="2"/>
        <Footprint value="FootprintGateBlocker4x4"/>
        <PlacementFootprint value="FootprintGateBlocker4x4"/>
    </CUnit>
    <CUnit id="TankFieldShrub1" parent="Storm_KingsCrest_Shrubbery">
        <FlagArray index="Invulnerable" value="1"/>
        <Footprint value="ShrubFootprint1x1"/>
        <PlacementFootprint value="ShrubFootprint1x1"/>
    </CUnit>
    <CUnit id="TankFieldShrub2" parent="Storm_KingsCrest_Shrubbery">
        <FlagArray index="Invulnerable" value="1"/>
        <Footprint value="ShrubFootprint2x2"/>
        <PlacementFootprint value="ShrubFootprint2x2"/>
    </CUnit>
    <CUnit id="TankFieldShrub4" parent="Storm_KingsCrest_Shrubbery">
        <FlagArray index="Invulnerable" value="1"/>
        <Footprint value="ShrubFootprint4x4"/>
        <PlacementFootprint value="ShrubFootprint4x4"/>
    </CUnit>
"#;
pub(crate) const PICTURE: &str = "CustomMiniMap.dds";
const DEPENDENCY: &str = "file:Mods\\HeroesData.StormMod";
const COMPONENTS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Components>
    <DataComponent Type="info">DocumentInfo</DataComponent>
    <DataComponent Type="mapi">MapInfo</DataComponent>
    <DataComponent Type="terr">t3Terrain.xml</DataComponent>
    <DataComponent Type="plob">Objects</DataComponent>
    <DataComponent Type="regi">Regions</DataComponent>
    <DataComponent Type="gada">GameData</DataComponent>
    <DataComponent Type="text" Locale="ruRU">GameText</DataComponent>
    <DataComponent Type="text" Locale="enUS">GameText</DataComponent>
</Components>
"#;

impl Arena {
    fn is_inside(&self, x: u32, y: u32) -> bool { (self.square[0]..self.square[2]).contains(&x) && (self.square[1]..self.square[3]).contains(&y) }
    fn is_in_a_base(&self, x: u32) -> bool { x < self.square[0] + BASE || x >= self.square[2] - BASE }
    fn sides(&self) -> Sides {
        self.sides.clone().unwrap_or_else(|| {
            // the one lane, from core to core: troops that are put on the arena walk along it as in any match
            let (left, right, middle) = (self.square[0] as f32, self.square[2] as f32, (self.square[1] + self.square[3]) as f32 / 2.0);
            let lane = (1..(self.square[2] - self.square[0]) / LINE).map(|k| [left + (LINE * k) as f32, middle]).collect();
            Sides { cores: [[left + 5.0, middle], [right - 5.0, middle]], starts: [[left + 13.0, middle], [right - 13.0, middle]], lanes: vec![lane] }
        })
    }
}
/// The sets of data a map stands on, by the names of their files, from its `DocumentInfo`.
pub fn packs_of(document: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(document).to_ascii_lowercase().split(['/', '\\']).filter_map(|part| Some(part.split_once(".stormmod")?.0.to_owned())).collect()
}
/// The sides of a map of ours begin elsewhere, or its troops go other ways.
pub fn put_sides(members: &mut [Member], square: [u32; 4], sides: &Sides) {
    let packs = members.iter().find(|member| member.name == "DocumentInfo").map(|member| packs_of(&member.bytes)).unwrap_or_default();
    for member in members {
        let new = match member.name.as_str() {
            "Objects" => objects(square, sides),
            "Regions" => regions(square, sides, false),
            "MapScript.galaxy" => script(sides, &packs),
            _ => continue,
        };
        member.bytes = new.into_bytes();
    }
}

pub(crate) fn header(magic: &[u8; 4], version: u32, words: &[u32]) -> Vec<u8> {
    let mut out = magic.to_vec();
    out.extend(version.to_le_bytes());
    words.iter().for_each(|w| out.extend(w.to_le_bytes()));
    out
}
/// The same for every cell, behind the map's size and four words of 0.
fn cells(size: [u32; 2], magic: &[u8; 4], version: u32, bytes: usize, each: &[u8]) -> Vec<u8> {
    let mut out = header(magic, version, &[size[0], size[1], 0, 0, 0, 0]);
    out.reserve((size[0] * size[1]) as usize * bytes);
    (0..size[0] * size[1]).for_each(|_| out.extend(each));
    out
}
fn cell_flags(size: [u32; 2]) -> Vec<u8> {
    let mut out = header(b"LFCT", 0x66, &[0, 0, 0, 0, size[0], size[1]]);
    out.resize(32 + (size[0] * size[1]) as usize, 0);
    out
}
/// One bit for each of a cell's eight triangles, behind the number of bits.
fn attribute(size: [u32; 2], set: impl Fn(u32, u32) -> bool) -> Vec<u8> {
    let mut out = (size[0] * size[1] * 8).to_le_bytes().to_vec();
    (0..size[1]).for_each(|y| (0..size[0]).for_each(|x| out.push(if set(x, y) { 0xff } else { 0 })));
    out
}

/// A vertex is `(a * scale - bias) + (b * scale - bias)` high; then 1: there is ground here. 0 is the second part's `bias / scale`.
const SCALE: f32 = 1.0 / 4096.0;
const BIAS: f32 = 1.0;
fn height_map(size: [u32; 2]) -> Vec<u8> {
    let vertices = (size[0] + 1) * (size[1] + 1);
    let mut out = header(b"HMAP", 0x65, &[size[0] + 1, size[1] + 1, 0, 0, 0, 0]);
    let one = [((HEIGHT + BIAS) / SCALE) as u16, (BIAS / SCALE) as u16, 1].map(u16::to_le_bytes).concat();
    (0..vertices).for_each(|_| out.extend(&one));
    out
}
/// The height the simulation goes by, in 1/256, and the level of the cliff, 1 as everywhere on the game's flat ground. The three words 0x1000
/// are the scale, 1 as a 20.12 number.
fn sync_height_map(size: [u32; 2]) -> Vec<u8> {
    let mut out = header(b"SMAP", 0x66, &[size[0] + 1, size[1] + 1, 0, 0, 0, 0x1000, 0x1000, 0x1000, 0, 0, 0, 0, 0, 0]);
    let vertex = [(HEIGHT * 256.0) as i16, 1].map(i16::to_le_bytes).concat();
    (0..(size[0] + 1) * (size[1] + 1)).for_each(|_| out.extend(&vertex));
    out
}

/// Which texture lies at a place, in cells.
fn texture_at(arena: &Arena, x: f32, y: f32) -> u8 {
    if arena.samples { return ((x / arena.size[0] as f32 * 8.0) as u8).min(7) }
    let (cx, cy) = (x as u32, y as u32);
    if !arena.is_inside(cx, cy) { return arena.around }
    if arena.sides.is_some() { return arena.floor }
    // From the square's middle, so that both sides are alike.
    let line = |v: f32, middle: u32| {
        let off = (v - middle as f32).rem_euclid(LINE as f32);
        off < 0.125 || off >= LINE as f32 - 0.125
    };
    let square = arena.square;
    let middle = [(square[0] + square[2]) / 2, (square[1] + square[3]) / 2];
    if line(x, middle[0]) || line(y, middle[1]) { return arena.lines }
    if arena.is_in_a_base(cx) { arena.base } else { arena.floor }
}
fn texture_info(arena: &Arena) -> Vec<u8> {
    let mut out = header(b"RTXT", 0x65, &[arena.size[0], arena.size[1], 1]);
    arena.ground.textures.iter().for_each(|t| { out.extend(t.as_bytes()); out.push(0) });
    for y in 0..arena.size[1] {
        for x in 0..arena.size[0] { out.extend([texture_at(arena, x as f32 + 0.5, y as f32 + 0.5), 0, 0, 0, 0, 0, 0, 0]) }
    }
    out
}
/// Eight layers of four bits a pixel, each in blocks of 64 by 64; the lowest layer is everywhere, the others lie over it.
fn masks(arena: &Arena) -> Vec<u8> {
    let [w, h] = arena.size.map(|n| n * MASK);
    let mut out = header(b"MASK", 0x66, &[0, w, h]);
    out.resize(64, 0);
    let mut all = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w { all[(y * w + x) as usize] = texture_at(arena, (x as f32 + 0.5) / MASK as f32, (y as f32 + 0.5) / MASK as f32) }
    }
    // the eight of a point make 15, as on the game's maps: a whole layer below another one shows through where its picture is higher
    for layer in 0..8 {
        let at = |x: u32, y: u32| if all[(y * w + x) as usize] == layer { 15u8 } else { 0 };
        for block in 0..(w / 64) * (h / 64) {
            let (bx, by) = (block % (w / 64) * 64, block / (w / 64) * 64);
            for y in 0..64 {
                for x in 0..32 { out.push(at(bx + x * 2, by + y) << 4 | at(bx + x * 2 + 1, by + y)) }
            }
        }
    }
    out
}
fn terrain(arena: &Arena) -> String {
    let [w, h] = arena.size;
    let list = |name: &str, one: &str, count: usize, value: &dyn Fn(usize) -> String| {
        let all: String = (0..count).map(|i| format!("            <{one} i=\"{i}\" {}/>\r\n", value(i))).collect();
        format!("        <{name} num=\"{count}\">\r\n{all}        </{name}>\r\n")
    };
    let sets = list("textureSetList", "textureSet", 8, &|i| format!("name=\"{}\"", if i == 0 { arena.ground.set.as_str() } else { "" }));
    let textures = list("textureList", "texture", 64, &|i| format!("name=\"{}\"", arena.ground.textures.get(i).map_or("", String::as_str)));
    let blocks = list("blockTextureSetList", "blockTextureSet", (w / 8 * (h / 8)) as usize, &|_| "tileSet=\"0\"".into());
    // One cliff cell for two by two of the ground's. None is taken, but without the list the engine welds a ground of no cells for ever (0x1196b40).
    let cliffs = format!("        <cliffCellList num=\"{}\" numOccupied=\"0\">\r\n        </cliffCellList>\r\n", w / 2 * (h / 2));
    format!(
        "<?xml version=\"1.0\" encoding=\"us-ascii\"?>\r\n<terrain version=\"114\">\r\n    <heightMap tileSet=\"{}\" \
         uvtiling=\"{:.6} {:.6} 0.000000 0.000000 \" dim=\"{} {} \" offset=\"0.000000 0.000000 0.000000 \" \
         scale=\"1.000000e+00 1.000000e+00 1.000000e+00 \">\r\n        <vertData quantizeBias=\"{BIAS:e}\" quantizeScale=\"{SCALE:e}\" \
         standardHeight=\"{HEIGHT:e}\" name=\"t3HeightMap\"/>\r\n        <masks name=\"t3TextureMasks\"/>\r\n{sets}{textures}{blocks}{cliffs}    \
         </heightMap>\r\n</terrain>\r\n",
        // 24 for the game's maps of 256 cells, 23.25 for 248, 20.25 for 216
        arena.ground.set, w as f32 * 3.0 / 32.0, h as f32 * 3.0 / 32.0, w + 1, h + 1
    )
}

/// Each player's start point: the five of a side in a row across the way to the other side, close enough for all of them to stand on a starting platform.
fn start_of(square: [u32; 4], sides: &Sides, slot: u32) -> [f32; 2] {
    let side = usize::from(slot >= 5);
    let ([x, y], [a, b]) = (sides.starts[side], sides.starts[1 - side]);
    let long = (a - x).hypot(b - y).max(1.0);
    let off = ((slot % 5) as f32 - 2.0) * if side == 0 { 1.0 } else { -1.0 } * 2.0;
    [x - (b - y) / long * off, y + (a - x) / long * off]
}
fn objects(square: [u32; 4], sides: &Sides) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<PlacedObjects Version=\"27\">\r\n");
    // a thing's `Rotation` is where it looks plus a quarter: 1.5708 looks along x, 4.7124 against it
    let turn = |side: usize| {
        let ([x, y], [a, b]) = (sides.cores[side], sides.cores[1 - side]);
        ((b - y).atan2(a - x) + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU)
    };
    let mut unit = |id: u32, kind: &str, player: u8, [x, y]: [f32; 2], turn: f32| {
        let _ = write!(
            out,
            "    <ObjectUnit Id=\"{id}\" Position=\"{x},{y},0\" Rotation=\"{turn:.4}\" Scale=\"1,1,1\" UnitType=\"{kind}\" Player=\"{player}\">\r\n        \
             <Flag Index=\"ForcePlacement\" Value=\"1\"/>\r\n    </ObjectUnit>\r\n"
        );
    };
    unit(ORDER_CORE, "KingsCore", ORDER, sides.cores[0], turn(0));
    unit(CHAOS_CORE, "KingsCore", CHAOS, sides.cores[1], turn(1));
    unit(103, "HallOfStormsLocationUnit", ORDER, sides.starts[0], turn(0));
    unit(104, "HallOfStormsLocationUnit", CHAOS, sides.starts[1], turn(1));
    for slot in 0..10 {
        let ([x, y], turn) = (start_of(square, sides, slot), turn(usize::from(slot >= 5)));
        let _ = write!(
            out,
            "    <ObjectPoint Id=\"{}\" Position=\"{x},{y},0\" Rotation=\"{turn:.4}\" Scale=\"1,1,1\" Type=\"StartLoc\" Name=\"Start {}\" Color=\"0,0,0,0\">\r\n        \
             <Flag Index=\"PointHidden\" Value=\"1\"/>\r\n    </ObjectPoint>\r\n",
            START + slot,
            slot + 1
        );
    }
    out + "</PlacedObjects>\r\n"
}
/// `whole`: a base is the whole end of the square; else what lies around its core and its start.
fn regions(square: [u32; 4], sides: &Sides, whole: bool) -> String {
    let [x0, y0, x1, y1] = square;
    let one = |id: u32, name: &str, quad: [u32; 4]| {
        format!(
            "    <region id=\"{id}\">\r\n        <name value=\"{name}\"/>\r\n        <shape type=\"rect\">\r\n            <quad value=\"{},{},{},{}\"/>\r\n        \
             </shape>\r\n    </region>\r\n",
            quad[0], quad[1], quad[2], quad[3]
        )
    };
    let around = |side: usize| {
        let (core, start) = (sides.cores[side], sides.starts[side]);
        let of = |k: usize, how: fn(f32, f32) -> f32, by: f32| ((how(core[k], start[k]) + by).round().max(0.0) as u32).clamp(square[k], square[k + 2]);
        [of(0, f32::min, -9.0), of(1, f32::min, -9.0), of(0, f32::max, 9.0), of(1, f32::max, 9.0)]
    };
    let bases = if whole { [[x0, y0, x0 + BASE, y1], [x1 - BASE, y0, x1, y1]] } else { [around(0), around(1)] };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<Regions>\r\n{}{}</Regions>\r\n",
        one(ORDER_BASE, "Order base", bases[0]),
        one(CHAOS_BASE, "Chaos base", bases[1])
    )
}
/// What the map editor asks of the script of its ground (`Command::Camp`, `Command::Light` of the engine): every ground of ours has it.
pub(crate) const FOR_THE_EDITOR: &str = r#"// A camp put on the map in the middle of a match: the same steps libMapM_gt_InitializeJungleCamps takes for each of the map's own.
void TankField_CampPost (int lp_camp, int lp_post, fixed lp_x, fixed lp_y, fixed lp_facing) {
    point lv_at;
    lv_at = Point(lp_x, lp_y);
    PointSetFacing(lv_at, lp_facing);
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mapDataDefenderSpawnPoints[lp_post] = lv_at;
}

void TankField_CampFlag (fixed lp_x, fixed lp_y, fixed lp_facing) {
    UnitCreate(1, "LootBannerSconce", c_unitCreateIgnorePlacement, libCore_gv_cOMPUTER_Neutral, Point(lp_x, lp_y), lp_facing, null);
}

// The map's light: what the game comes back to after an event, and at once. Empty: the ground's own, as heroeslib sets it.
void TankField_Light (string lp_light) {
    string lv_light;
    lv_light = lp_light;
    if (lv_light == "") {
        lv_light = CatalogFieldValueGet(c_gameCatalogTerrain, GameTerrainSet(), "Lighting", c_playerAny);
    }
    libCore_gv_mAPMapLight = lv_light;
    libGame_gf_SetStormMapLighting(lv_light, PlayerGroupAll(), 0.0);
}

// After TankField_Camp: who stands at a post and which way, how many of them there are; and who goes with the side that takes the camp.
void TankField_CampGuard (int lp_camp, int lp_count, int lp_post, string lp_unit, fixed lp_x, fixed lp_y, fixed lp_facing) {
    TankField_CampPost(lp_camp, lp_post, lp_x, lp_y, lp_facing);
    // whether he is beaten and does not die is the kind's own
    if (libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderUnitTypes[lp_post] != lp_unit) {
        libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderCoweringUnit[lp_post] = lp_unit == libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderUnitTypes[1] && libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderCoweringUnit[1];
        libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderUnitTypes[lp_post] = lp_unit;
    }
    libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderNumberofCreeps = lp_count;
}

void TankField_CampMerc (int lp_camp, int lp_count, int lp_place, string lp_unit) {
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mercNumberOfMinionsSpawned = lp_count;
    if (lp_count > 0) {
        libMapM_gv_jungleCreepCamps[lp_camp].lv_mercSpawnedMinionUnitType[lp_place] = lp_unit;
        libMapM_gv_jungleCreepCamps[lp_camp].lv_mercSpawnedMinionAIThreatValueforAITeamDelegateSystem[lp_place] = CatalogFieldValueGetAsFixed(c_gameCatalogUnit, lp_unit, "AIBaseThreat", libCore_gv_cOMPUTER_Neutral);
    }
}

// What gives out the turret, the healing, the sight of the camps of Volskaya: their library looks for it inside the leash.
void TankField_CampChest (fixed lp_x, fixed lp_y, fixed lp_facing) {
    UnitCreate(1, "OWPickupChest", c_unitCreateIgnorePlacement, libCore_gv_cOMPUTER_Neutral, Point(lp_x, lp_y), lp_facing, null);
}

// ---- points to be captured
// The beacon stands there already. Who holds it owns the unit.
void TankField_Point (unit lp_beacon, fixed lp_radius, fixed lp_seconds) {
    libGame_gf_CapturePointCreate(lp_beacon, lp_radius, lp_seconds, 0.0, libGame_ge_CapturePointDecay_DoNotDecay, libGame_ge_CapturePointDecay_Owner, true);
}

// ---- machines
// How long each of them goes when somebody has got in, in the order of libMapM_gv_vehicle. 0: until it is broken.
fixed[31] TankField_lives;
trigger TankField_Enters;

// The side's own computer has it, nobody's is for both: who is an enemy of its owner cannot get in.
void TankField_MachineOpen (unit lp_machine, int lp_player) {
    int lv_player;
    UnitSetOwner(lp_machine, lp_player, true);
    if (UnitHasBehavior2(lp_machine, "GenericVehicleBehaviorEmpty") == false) {
        UnitBehaviorAdd(lp_machine, "GenericVehicleBehaviorEmpty", lp_machine, 1);
    }
    UnitBehaviorRemove(lp_machine, "DragonShrineDeactivated", 1);
    UnitSetState(lp_machine, c_unitStateHighlightable, true);
    for (lv_player = 1; lv_player <= 10; lv_player += 1) {
        UnitSetStateForPlayer(lp_machine, c_unitStateTargetable, lv_player, lp_player == 0 || PlayerGetAlliance(lp_player, c_allianceIdPassive, lv_player));
    }
}

void TankField_MachineShut (unit lp_machine) {
    int lv_player;
    UnitSetOwner(lp_machine, libCore_gv_cOMPUTER_Neutral, true);
    UnitBehaviorRemove(lp_machine, "GenericVehicleBehaviorEmpty", 1);
    UnitBehaviorAdd(lp_machine, "DragonShrineDeactivated", lp_machine, 1);
    UnitSetState(lp_machine, c_unitStateHighlightable, false);
    for (lv_player = 1; lv_player <= 10; lv_player += 1) {
        UnitSetStateForPlayer(lp_machine, c_unitStateTargetable, lv_player, false);
    }
}

// As libMapM_gt_MMGardensDragonStatueUsed does it with the dragon: its time begins when somebody has got in.
bool TankField_Enters_Func (bool testConds, bool runActions) {
    unit lv_machine;
    fixed lv_lives;
    int lv_player;
    if (!runActions) {
        return true;
    }
    lv_machine = libGame_gf_UseVehicleVehicleUnit();
    lv_lives = TankField_lives[libMapM_gf_GetVehicleIndexOfUnit(lv_machine)];
    for (lv_player = 1; lv_player <= 10; lv_player += 1) {
        UnitSetStateForPlayer(lv_machine, c_unitStateTargetable, lv_player, true);
    }
    UnitSetState(lv_machine, c_unitStateStatusBar, true);
    if (lv_lives > 0.0) {
        UnitBehaviorAdd(lv_machine, "VehicleDragonTimedLife", libGame_gf_UseVehiclePassengerHero(), 1);
        UnitBehaviorSetDuration(lv_machine, "VehicleDragonTimedLife", lv_lives);
        UnitBehaviorSetDurationRemaining(lv_machine, "VehicleDragonTimedLife", lv_lives);
    }
    return true;
}

void TankField_Machine (unit lp_machine, fixed lp_lives, fixed lp_life, fixed lp_speed) {
    if (TankField_Enters == null) {
        TankField_Enters = TriggerCreate("TankField_Enters_Func");
        libGame_gf_HeroEnteredVehicleInstant(TankField_Enters);
    }
    libMapM_gf_AddVehicle(lp_machine);
    TankField_lives[libMapM_gf_GetVehicleIndexOfUnit(lp_machine)] = lp_lives;
    if (lp_life > 0.0) {
        UnitSetPropertyFixed(lp_machine, c_unitPropLifeMax, lp_life);
        UnitSetPropertyFixed(lp_machine, c_unitPropLife, lp_life);
    }
    if (lp_speed > 0.0) {
        UnitSetPropertyFixed(lp_machine, c_unitPropMovementSpeed, lp_speed);
    }
}

// So many hundredths of its whole life.
// A fixed ends at 524287: the life of a fort times its hundredths would not go in.
void TankField_Strike (unit lp_unit, fixed lp_percent) {
    fixed lv_life;
    lv_life = UnitGetPropertyFixed(lp_unit, c_unitPropLife, c_unitPropCurrent) - UnitGetPropertyFixed(lp_unit, c_unitPropLifeMax, c_unitPropCurrent) * (lp_percent / 100.0);
    if (lv_life <= 0.0) {
        UnitKill(lp_unit);
    }
    else {
        UnitSetPropertyFixed(lp_unit, c_unitPropLife, lv_life);
    }
}

// ---- fog of war: from now on a side sees what its own see. The way back out of the trial brings the sight of everything back.
void TankField_Fog () {
    int lv_player;
    for (lv_player = 1; lv_player <= 10; lv_player += 1) {
        VisRevealerEnable(TankField_sees[lv_player], false);
    }
}
// All of it again: one match goes from training to training, and only some of them have the fog.
void TankField_NoFog () {
    int lv_player;
    for (lv_player = 1; lv_player <= 10; lv_player += 1) {
        VisRevealerEnable(TankField_sees[lv_player], true);
    }
}

// ---- towns: what stands together falls together. As libGame_gt_InitializeTownSystem gathers them, the hall first; it knows them by the
// town's region, here each is told of by its place.
void TankField_Town (int lp_town, int lp_lane, int lp_owner, fixed lp_left, fixed lp_bottom, fixed lp_right, fixed lp_top, int lp_last) {
    if (lp_town == 1) {
        libGame_gv_teams[libGame_gv_teamOrderIndex_C].lv_townsRemaining = 0;
        libGame_gv_teams[libGame_gv_teamChaosIndex_C].lv_townsRemaining = 0;
    }
    libGame_gv_townTownCount = lp_town;
    libGame_gv_townTownData[lp_town].lv_lane = lp_lane;
    libGame_gv_townTownData[lp_town].lv_owner = lp_owner;
    libGame_gv_townTownData[lp_town].lv_townRegion = RegionRect(lp_left, lp_bottom, lp_right, lp_top);
    libGame_gv_townTownData[lp_town].lv_makesCoreVulnerableWhenKilled = lp_last == 1;
    libGame_gv_townTownData[lp_town].lv_structureCount = 0;
    libGame_gv_townTownData[lp_town].lv_structuresAlive = 0;
    libGame_gv_teams[libGame_gf_TeamNumberOfPlayer(lp_owner)].lv_townsRemaining += 1;
}

void TankField_TownPart (int lp_town, fixed lp_x, fixed lp_y) {
    unitgroup lv_there;
    unit lv_unit;
    int lv_owner;
    int lv_enemy;
    int lv_left;
    int lv_kind;
    lv_owner = libGame_gv_townTownData[lp_town].lv_owner;
    lv_enemy = libCore_gv_cOMPUTER_TeamOrder;
    if (lv_owner == libCore_gv_cOMPUTER_TeamOrder) {
        lv_enemy = libCore_gv_cOMPUTER_TeamChaos;
    }
    lv_there = UnitGroup(null, lv_owner, RegionCircle(Point(lp_x, lp_y), 1.0), UnitFilter(0, 0, (1 << c_targetFilterMissile), (1 << (c_targetFilterDead - 32)) | (1 << (c_targetFilterHidden - 32))), 0);
    for (lv_left = UnitGroupCount(lv_there, c_unitCountAll); lv_left > 0; lv_left -= 1) {
        lv_unit = UnitGroupUnitFromEnd(lv_there, lv_left);
        lv_kind = libGame_gf_TownGetTownStructurePresetFromUnit(lv_unit);
        if (lv_kind != libGame_ge_TownStructureTypes_None) {
            libGame_gf_TownAddStructureToTownArray(lp_town, lv_unit, lv_kind, lv_enemy);
            return;
        }
    }
}

// The home of a side at its Hall of Storms, as every battlefield's own script sets it (gt_HookupRegionData of Cursed Hollow): its own are
// healed and out of harm there, its enemies are thrown out. The game's region is a diamond and a circle, together as large as a circle of
// 5.8. An enemy lands on the way to the core, 11.3 of its 17.7, or 10 from the hall half a quarter to the left or to the right of it.
void TankField_Home (int lp_team) {
    point lv_hall;
    point lv_core;
    point lv_left;
    point lv_right;
    fixed lv_way;
    region lv_home;
    if (libGame_gv_teams[lp_team].lv_hearthStone == null || libGame_gv_teams[lp_team].lv_core == null) {
        return;
    }
    lv_hall = UnitGetPosition(libGame_gv_teams[lp_team].lv_hearthStone);
    lv_core = UnitGetPosition(libGame_gv_teams[lp_team].lv_core);
    lv_way = AngleBetweenPoints(lv_hall, lv_core);
    lv_left = PointWithOffsetPolar(lv_hall, 10.0, lv_way + 45.0);
    lv_right = PointWithOffsetPolar(lv_hall, 10.0, lv_way - 45.0);
    if (PointPathingPassable(lv_left) == false) {
        lv_left = null;
    }
    if (PointPathingPassable(lv_right) == false) {
        lv_right = null;
    }
    lv_home = RegionCircle(lv_hall, 5.8);
    libMapM_gf_MapSetRepulseRegion(lp_team, lv_home, PointWithOffsetPolar(lv_hall, MaxF(DistanceBetweenPoints(lv_hall, lv_core) * 0.64, 7.0), lv_way), lv_left, lv_right, null);
    libMapM_gf_MapSetSafeRegion(lp_team, lv_home);
}

// All are told of: the wells get their signs on the minimap, the computers' heroes learn of the towns.
void TankField_TownsStand () {
    int lv_town;
    TankField_Home(libGame_gv_teamOrderIndex_C);
    TankField_Home(libGame_gv_teamChaosIndex_C);
    libCore_gv_sYSTowns = true;
    for (lv_town = 1; lv_town <= libGame_gv_townTownCount; lv_town += 1) {
        libGame_gf_TownAddMoonwellMinimapIconstoTown(lv_town);
    }
    libGame_gf_SendEventTownDataInitialized();
}

// What no one can walk through: a unit nobody sees, on its cells.
void TankField_Wall (string lp_unit, fixed lp_x, fixed lp_y) {
    UnitCreate(1, lp_unit, c_unitCreateIgnorePlacement, 0, Point(lp_x, lp_y), 270.0, null);
}

// How it looks: any model of the data instead of its own.
void TankField_Looks (unit lp_unit, string lp_model, fixed lp_scale) {
    if (lp_model != "-") {
        libNtve_gf_SendActorMessageToUnit(lp_unit, "ModelSwap " + lp_model);
    }
    if (lp_scale > 0.0) {
        libNtve_gf_SendActorMessageToUnit(lp_unit, "SetScale " + FixedToString(lp_scale, 2));
    }
}

void TankField_Camp (int lp_camp, int lp_defenders, int lp_mercs, fixed lp_x, fixed lp_y, fixed lp_facing, fixed lp_leash, fixed lp_first, fixed lp_again, fixed lp_radius, fixed lp_capture) {
    point lv_at;
    lv_at = Point(lp_x, lp_y);
    PointSetFacing(lv_at, lp_facing);
    libCore_gv_sYSJungleCreepCamps = true;
    if (libMapM_gv_jungleNumberOfCreepCamps < lp_camp) {
        libMapM_gv_jungleNumberOfCreepCamps = lp_camp;
    }
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mapDataCampType = libMapM_ge_JungleCampTypes_MercCamp;
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mapDataCampDefenderType = lp_defenders;
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mapDataMercSpawnType = lp_mercs;
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mapDataCampCaptainSpawnPoint = lv_at;
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mapDataDefenderLeashRegion = RegionCircle(lv_at, lp_leash);
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mercMercCampHasSingleWaypoint[1] = true;
    libMapM_gv_jungleCreepCamps[lp_camp].lv_mercMercCampHasSingleWaypoint[2] = true;
    libCore_gf_DataLootContentLoadBannerDataIntoIndex("NeutralMercCamp", libCore_gv_cOMPUTER_Hostile);
    libMapM_gf_JungleInitializeDefenderData(lp_camp);
    if (lp_again > 0.0) {
        libMapM_gv_jungleCreepCamps[lp_camp].lv_defenderRespawnTime = lp_again;
    }
    libMapM_gf_JungleInitializeMercCampData(lp_camp);
    TriggerAddEventTimer(libMapM_gt_JungleCreepCampRespawnTimerExpires, libMapM_gv_jungleCreepCamps[lp_camp].lv_stateCreepBirthTimer);
    UnitCreate(1, "TownMercCampCaptureBeacon", c_unitCreateIgnorePlacement, libCore_gv_cOMPUTER_Neutral, lv_at, lp_facing, null);
    libMapM_gv_jungleCreepCamps[lp_camp].lv_captureCircleOfPowerUnit = UnitLastCreated();
    libGame_gf_CapturePointCreate(UnitLastCreated(), lp_radius, lp_capture, 0.0, libGame_ge_CapturePointDecay_DoNotDecay, libGame_ge_CapturePointDecay_Owner, false);
    libMapM_gv_jungleCreepCamps[lp_camp].lv_captureCapturePointIndex = libGame_gf_LastCreatedCapturePoint();
    libGame_gf_CapturePointDisable(libMapM_gv_jungleCreepCamps[lp_camp].lv_captureCapturePointIndex);
    libMapM_gf_JungleInitializeCreepCamp(lp_camp);
    TimerStart(libMapM_gv_jungleCreepCamps[lp_camp].lv_stateCreepBirthTimer, MaxF(lp_first, 0.125), false, c_timeGame);
    TimerStart(libMapM_gv_jungleCreepCamps[lp_camp].lv_stateCreepRespawnTimer, MaxF(lp_first, 0.125) + libMapM_gv_bALJungleBirthDelay, false, c_timeGame);
}
"#;
/// The kinds the common library knows: `libMapM_gf_Initialize...MercType` with the number of the guards the editor gives them (camp.rs of the model).
const COMMON_CAMPS: [(&str, &str); 4] = [
    ("SiegeTroopers", "libMapM_gf_InitializeSiegeTrooperMercType(libMapM_ge_JungleCampDefenderTypes_SiegeCamp2, UnitTypeGetName(\"MercSiegeTrooperLaner\"))"),
    ("Hellbats", "libMapM_gf_InitializeHellbatMercType(libMapM_ge_JungleCampDefenderTypes_SiegeCamp2, UnitTypeGetName(\"TerranHellbat\"), libMapM_gv_genericMercCampInitialSpawnDelay_C, 180.0, true)"),
    ("Sappers", "libMapM_gf_InitializeSapperMercType(libMapM_ge_JungleCampDefenderTypes_SiegeCamp2, UnitTypeGetName(\"MercGoblinSapperLaner\"), libMapM_gv_genericMercCampInitialSpawnDelay_C, 180.0)"),
    ("Summoner", "libMapM_gf_InitializeSummonerMercType(libMapM_ge_JungleCampDefenderTypes_BruiserCamp2, UnitTypeGetName(\"MercSummonerLaner\"), UnitTypeGetName(\"MercSummonerLanerMinion\"))"),
];
/// The libraries of the game's sets, the sets that bring each of them, and the camps it knows: the number of the guards in the script's own list
/// (camp.rs of the model), and what fills their data. A trigger's function is called as the engine calls it: without its
/// conditions, with its actions.
struct PackLibrary {
    name: &'static str,
    packs: &'static [&'static str],
    camps: &'static [(&'static str, &'static str)],
}
const PACK_LIBRARIES: [PackLibrary; 3] = [
    PackLibrary {
        name: "OVER",
        packs: &["overwatchdata", "volskayadata", "hanamuradata"],
        camps: &[("Turret", "libOVER_gf_InitTurretMercCampSiegeCamp1()"), ("Bruisers", "libOVER_gf_InitTrioGroupMercCampSiegeCamp3()"), ("Healing", "libOVER_gf_InitIndividualMercCampBruiserCamp3()")],
    },
    PackLibrary { name: "566061C9", packs: &["starcraft", "braxisholdoutdata", "warheadjunctiondata"], camps: &[("Goliaths", "lib566061C9_gt_MMSCInitializeMercCampData_Func(false, true)")] },
    PackLibrary { name: "WJDA", packs: &["warheadjunctiondata"], camps: &[("Slime", "libWJDA_gt_MMSC2InitSlimeBossMercCampData_Func(false, true)")] },
];
/// The game's own libraries make the match: the heroes come from the lobby, the interface, talents, experience and death as in any other. What
/// makes a battleground of it stays off: towns, camps, minion waves, the opening film (`libStEx_gf_PlayMapMechanicTutorial` leaves when the
/// map has no name), the countdown and the voices with it.
/// The music is that of the game's own practice map ((10)trymemode.stormmap, gt_HookupGlobalVariables): without any the engine plays to who
/// looks on the music of the main menu (gameuidata.xml, ObserverSoundtrack).
fn script(sides: &Sides, packs: &[String]) -> String {
    let presets: &[&str] = match sides.lanes.len() {
        2 => &["Top", "Bottom"],
        3.. => &["Top", "Middle", "Bottom"],
        _ => &["Middle"],
    };
    let mut lanes = format!("    libGame_gv_laneCount = {};\n", sides.lanes.len().min(3));
    for (k, (lane, preset)) in sides.lanes.iter().zip(presets).enumerate() {
        let k = k + 1;
        let _ = writeln!(lanes, "    libGame_gv_laneData[{k}].lv_laneNamePreset = libGame_ge_LaneNamePresets_{preset};");
        for (n, [x, y]) in lane.iter().enumerate() {
            let _ = writeln!(lanes, "    libGame_gv_laneData[{k}].lv_waypoints[{}] = Point({x:.1}, {y:.1});", n + 1);
        }
        let _ = writeln!(lanes, "    libGame_gv_laneData[{k}].lv_waypointCount = {};", lane.len());
        // the cores stand at its ends
        let _ = writeln!(lanes, "    libGame_gv_laneData[{k}].lv_orderStructures[1] = UnitFromId({ORDER_CORE});\n    libGame_gv_laneData[{k}].lv_chaosStructures[1] = UnitFromId({CHAOS_CORE});\n    libGame_gv_laneData[{k}].lv_structureCount = 1;");
    }
    let music = ["MX_RavensCourt_Intro", "MX_RavensCourt_LVL_1", "MX_RavensCourt_LVL_10", "MX_RavensCourt_LVL_20"].map(|name| Some(name.to_owned()));
    sandbox_script([Some(ORDER_BASE), Some(CHAOS_BASE)], [Some(ORDER_CORE), Some(CHAOS_CORE)], Some(PICTURE), &music, &lanes, packs)
}

/// Reuse the sandbox rules on a battleground. Read only the map's numeric references,
/// never execute or splice script text from the source archive into the new script.
/// A map that has no base or no core (Trial Grounds, the missions) leaves the reference empty in its own script too: the game's libraries ask
/// for it before they use it.
/// `packs`: the sets of data the map stands on, by the names of their files.
pub fn battleground_script(source: &str, packs: &[String]) -> String {
    let reference = |field: &str, function: &str| -> Option<u32> {
        source.lines().filter_map(|line| line.trim().strip_prefix(field))
            .filter_map(|rest| rest.trim_start().strip_prefix('='))
            .filter_map(|rest| rest.trim_start().strip_prefix(function))
            .filter_map(|rest| rest.strip_prefix('(')?.split_once(')')?.0.trim().parse::<u32>().ok())
            .next()
    };
    let bases = [
        reference("libCore_gv_mAPOrderBaseRegion", "RegionFromId"),
        reference("libCore_gv_mAPChaosBaseRegion", "RegionFromId"),
    ];
    let cores = [
        reference("libGame_gv_teams[libGame_gv_teamOrderIndex_C].lv_core", "UnitFromId"),
        reference("libGame_gv_teams[libGame_gv_teamChaosIndex_C].lv_core", "UnitFromId"),
    ];
    // The minimap's picture and the music by their names, where the script gives them; without a name the map has the picture of its MapInfo.
    let named = |field: &str| -> Option<String> {
        source.lines().find_map(|line| {
            let name = line.trim().strip_prefix(field)?.trim_start().strip_prefix('=')?.trim().strip_prefix('"')?.strip_suffix("\";")?;
            (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.\\".contains(c))).then(|| name.to_owned())
        })
    };
    let music = [0, 1, 2, 3].map(|n| named(&format!("libCore_gv_mAPMapSoundtrack[{n}]")));
    sandbox_script(bases, cores, named("libCore_gv_mAPMapImage").as_deref(), &music, "", packs)
}

fn sandbox_script(bases: [Option<u32>; 2], cores: [Option<u32>; 2], image: Option<&str>, music: &[Option<String>; 4], lanes: &str, packs: &[String]) -> String {
    let mut places: String = [
        ("libCore_gv_mAPOrderBaseRegion", "RegionFromId", bases[0]),
        ("libCore_gv_mAPChaosBaseRegion", "RegionFromId", bases[1]),
        ("libGame_gv_teams[libGame_gv_teamOrderIndex_C].lv_core", "UnitFromId", cores[0]),
        ("libGame_gv_teams[libGame_gv_teamChaosIndex_C].lv_core", "UnitFromId", cores[1]),
    ]
    .into_iter()
    .filter_map(|(field, function, id)| Some(format!("    {field} = {function}({});\n", id?)))
    .collect();
    if let Some(image) = image {
        places += &format!("    libCore_gv_mAPMapImage = \"{image}\";\n");
    }
    for (n, name) in music.iter().enumerate().filter_map(|(n, name)| Some((n, name.as_ref()?))) {
        places += &format!("    libCore_gv_mAPMapSoundtrack[{n}] = \"{name}\";\n");
    }
    const LIBRARIES: [(&str, &str); 10] = [
        ("NativeLib", "Ntve"), ("HeroesLib", "Core"), ("GameLib", "Game"), ("MapMechanicsLib", "MapM"), ("AILib", "AIAI"), ("UILib", "UIUI"),
        ("StartingExperienceLib", "StEx"), ("SoundLib", "Sond"), ("GameDataHelperLib", "GDHL"), ("SupportLib", "Sprt"),
    ];
    let of_packs: Vec<&PackLibrary> = PACK_LIBRARIES.iter().filter(|library| packs.iter().any(|pack| library.packs.contains(&pack.as_str()))).collect();
    let includes: String = LIBRARIES.iter().map(|(file, _)| format!("include \"TriggerLibs/{file}\"\r\n")).chain(of_packs.iter().map(|library| format!("include \"Lib{}\"\r\n", library.name))).collect();
    let begin: String = LIBRARIES.iter().map(|(_, short)| *short).chain(of_packs.iter().map(|library| library.name)).map(|short| format!("    lib{short}_InitLib();\r\n")).collect();
    // what the camps of the sets are, as their own libraries say it
    let kinds: String = COMMON_CAMPS.iter().chain(of_packs.iter().flat_map(|library| library.camps)).map(|(kind, call)| format!("    if (lp_kind == \"{kind}\") {{\r\n        {call};\r\n    }}\r\n")).collect();
    let camps = format!("// A kind of camp of the game's sets: its guards, times and rewards, before one of them is made.\r\nvoid TankField_CampKind (string lp_kind) {{\r\n{kinds}}}\r\n");
    let body = format!(
        r#"
trigger Arena_Begin;
trigger Arena_NoCountdown;
trigger Arena_Over;
revealer[11] TankField_sees;

bool Arena_NoCountdown_Func (bool testConds, bool runActions) {{
    return true;
}}

// A core is gone. Ten seconds behind the words of victory the game's script sends everybody out to the score screen (KickFromGame), which is
// not there: the engine ends itself. So it is stopped before that, and the match stands with its end on the screen.
bool Arena_Over_Func (bool testConds, bool runActions) {{
    if (!runActions) {{
        return true;
    }}

    Wait(5.0, c_timeGame);
    TriggerStop(libGame_gt_DetermineWinningTeam);
    return true;
}}

bool Arena_Begin_Func (bool testConds, bool runActions) {{
    int lv_player;
    if (!runActions) {{
        return true;
    }}

    for (lv_player = 1; lv_player <= 10; lv_player += 1) {{
        VisRevealerCreate(lv_player, RegionEntireMap());
        TankField_sees[lv_player] = VisRevealerLastCreated();
    }}
    libCore_gv_sYSGameMode = libCore_ge_GameModes_Sandbox;
    libCore_gv_sYSTowns = false;
    libCore_gv_sYSMinionAI = true;
    libCore_gv_sYSTowerAI = true;
    libCore_gv_sYSMinionSpawningOn = false;
{places}    libCore_gv_bALOpenTheGatesDelay = 1.0;
    libGame_gv_announceCountdownCallback = Arena_NoCountdown;
{lanes}    TriggerExecute(libCore_gt_InitializeStormMod, true, false);
    return true;
}}

{FOR_THE_EDITOR}
{SCRIPT}
{SCENE}
{camps}
void InitMap () {{
{begin}    Arena_NoCountdown = TriggerCreate("Arena_NoCountdown_Func");
    Arena_Over = TriggerCreate("Arena_Over_Func");
    libGame_gf_GameOverEvent(Arena_Over);
    Arena_Begin = TriggerCreate("Arena_Begin_Func");
    TriggerAddEventMapInit(Arena_Begin);
}}
"#
    );
    includes + &body.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// All it stands on, written as the game's own maps write it.
fn dependencies(packs: &[String]) -> Vec<String> {
    std::iter::once(DEPENDENCY.to_owned()).chain(packs.iter().map(|pack| format!("file:Mods\\heroesmapmods/battlegroundmapmods/{pack}.stormmod"))).collect()
}
pub(crate) fn document_info(packs: &[String]) -> String {
    let all: String = dependencies(packs).iter().map(|one| format!("        <Value>{one}</Value>\r\n")).collect();
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<DocInfo>\r\n    <Dependencies>\r\n{all}    </Dependencies>\r\n</DocInfo>\r\n")
}
pub(crate) fn document_header(numbers: [u32; 2], packs: &[String]) -> Vec<u8> {
    let all = dependencies(packs);
    let mut out = header(b"oreH", 8, &[]); // the header's version; then the game the file is for and its build
    out.extend(b"oreH");
    out.extend([516u16, 3127].map(u16::to_le_bytes).concat());
    out.extend([94826u32, 94826, 0, numbers[0], numbers[1], 10, 0, all.len() as u32].map(u32::to_le_bytes).concat());
    for one in &all {
        out.extend(one.as_bytes());
        out.push(0);
    }
    out.extend(0u32.to_le_bytes()); // names in the languages: the map has them in its own strings
    out
}
pub(crate) fn map_info(set: &str, size: [u32; 2], square: [u32; 4], height: f32) -> Vec<u8> {
    const FLAGS: u32 = 0x4020; // those of the game's own battlegrounds; bit 14: no ground lies below the base height
    let mut out = b"IpaM".to_vec();
    let word = |out: &mut Vec<u8>, v: u32| out.extend(v.to_le_bytes());
    let string = |out: &mut Vec<u8>, s: &str| { out.extend(s.as_bytes()); out.push(0) };
    word(&mut out, 0x27);
    // 0x6cea70: the header's number, out of its sizes, flags and the length of the set's name.
    let [w, h] = [square[2] - square[0], square[3] - square[1]];
    let number = size[1] * 7 + set.len() as u32 + (w * w + h * h) * 2 + size[0] * 3 - FLAGS.count_ones() - 17;
    [number, 0, size[0], size[1], 1, 1].into_iter().for_each(|v| word(&mut out, v));
    string(&mut out, PICTURE); // +0x258
    string(&mut out, ""); // +0x378
    [2, 0].into_iter().for_each(|v| word(&mut out, v)); // +0x498, +0x49c
    string(&mut out, "BlackNoUnhide");
    string(&mut out, set);
    square.into_iter().for_each(|v| word(&mut out, v));
    word(&mut out, (height * 4096.0) as u32 - 0x1000); // the base height, below the ground
    word(&mut out, 0); // +0x568: no picture of the loading
    string(&mut out, "");
    out.extend([0; 2]);
    [0i32, -1, 0, 0, 800, 600].into_iter().for_each(|v| word(&mut out, v as u32)); // +0x690
    string(&mut out, ""); // +0x6b8
    out.extend([0; 2]); // +0x7d8
    out.extend([0; 2]); // +0x7f8
    [FLAGS, 1, 2, 0x1800, 0, 0].into_iter().for_each(|v| word(&mut out, v)); // +0x808 .. +0x81c
    out.push(0);
    word(&mut out, 0); // +0x828
    out.extend([0; 2]); // +0x7e8
    // The players: neutral, ten to play, the two teams' own, the hostile one. Control: 1 user, 3 neutral, 4 hostile.
    let players: Vec<(u8, u32, u32, &str, u32)> = [(0, 3, 10, "", 0)]
        .into_iter()
        .chain((1..=10).map(|n| (n, 1, if n <= 5 { 2 } else { 6 }, "Prot", START + n as u32 - 1)))
        .chain([(ORDER, 4, 2, "", 0), (CHAOS, 4, 1, "", 0), (15, 4, 0, "", 0)])
        .collect();
    word(&mut out, players.len() as u32);
    for (id, control, colour, race, start) in players {
        out.push(id);
        [control, colour].into_iter().for_each(|v| word(&mut out, v));
        string(&mut out, race);
        [0, start, 0].into_iter().for_each(|v| word(&mut out, v));
        string(&mut out, "");
    }
    out.extend([0; 28]); // 0x6d07a0: no teams of the map's own
    // 0x6d01f0: what part of the world the map's picture shows: all of it.
    [3u32, 0, 2, 2, 0, 0, size[0], size[1]].into_iter().for_each(|v| word(&mut out, v));
    out
}

/// The small map: the square, its lines and the bases, four pixels to a cell, 32 bits a pixel.
/// So many pixels of the minimap's picture lie on a cell, whatever its size: measured by its colors on the screen, and those of the game have as many
/// (Cursed Hollow: 512 by 432 for 256 by 216 cells).
pub const PIXELS: usize = 2;
fn picture_head([w, h]: [u32; 2]) -> Vec<u8> {
    let mut out = b"DDS ".to_vec();
    let mut head = [0u32; 31];
    (head[0], head[1], head[2], head[3], head[4], head[6]) = (124, 0x100f, h, w, w * 4, 1);
    (head[18], head[19], head[21]) = (32, 0x41, 32);
    (head[22], head[23], head[24], head[25], head[26]) = (0xff0000, 0xff00, 0xff, 0xff000000, 0x1000);
    head.iter().for_each(|v| out.extend(v.to_le_bytes()));
    out
}
/// The minimap's picture, the upper row first.
pub fn put_picture(members: &mut [Member], size: [u32; 2], pixels: &[[u8; 3]]) {
    if let Some(member) = members.iter_mut().find(|member| member.name == PICTURE) {
        member.bytes = picture_head(size);
        member.bytes.extend(pixels.iter().flat_map(|[r, g, b]| [*b, *g, *r, 255]));
    }
}
fn picture(arena: &Arena) -> Vec<u8> {
    let [w, h] = arena.size.map(|n| n * PIXELS as u32);
    let mut out = picture_head([w, h]);
    let plain = Arena { floor: 0, lines: 1, around: 2, base: 3, size: arena.size, square: arena.square, sides: arena.sides.clone(), ..Arena::default() };
    for y in 0..h {
        for x in 0..w {
            let [cx, cy] = [(x as f32 + 0.5) / PIXELS as f32, arena.size[1] as f32 - (y as f32 + 0.5) / PIXELS as f32];
                        let [r, g, b] = match texture_at(&plain, cx, cy) {
                1 => [120u8, 130, 150],
                2 => [18, 20, 28],
                3 if cx < arena.size[0] as f32 / 2.0 => [44, 62, 96],
                3 => [96, 48, 52],
                _ => [60, 64, 76],
            };
            out.extend([b, g, r, 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stormmap::{parse_map_players, MapInfo, TerrainCellFlags, TerrainCliffLevels, TerrainDocument, TextureMasks};
    use hots_game_data::Blob;

    #[test]
    fn our_own_readers_read_the_arena() {
        let all = members(&Arena::default());
        let blob = |name: &str| Blob::from_vec(all.iter().find(|m| m.name == name).unwrap().bytes.clone());
        let info = MapInfo::parse(&blob("MapInfo")).unwrap();
        assert_eq!(([info.width, info.height], info.playable_bounds), (SIZE, SQUARE));
        assert_eq!(parse_map_players(&blob("MapInfo")).unwrap().len(), 14);
        let ground = TerrainDocument::parse(&blob("t3Terrain.xml"), &blob("t3HeightMap")).unwrap();
        assert!(ground.heights.iter().all(|h| *h == HEIGHT));
        assert_eq!(TerrainCellFlags::parse(&blob("t3CellFlags")).unwrap().hidden_count(), 0);
        assert_eq!(TerrainCliffLevels::parse(&blob("t3SyncCliffLevel")).unwrap().level(3, 3), 1);
        assert_eq!(TextureMasks::parse(&blob("t3TextureMasks")).unwrap().layers.len(), 8);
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
