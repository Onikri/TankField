//! Which sets of cliffs the game's maps take for pits (the lowest height), and how the floor of a pit is marked.
use hots_game_data::StormMapStorage;
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<_> = std::fs::read_dir(std::env::args().nth(1).ok_or("a folder")?)?.filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stormmap"))).collect();
    files.sort();
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("tf-98785") || name.contains("own-") || name.contains("tank-") { continue }
        let Ok(map) = StormMapStorage::open(&path) else { continue };
        let (Ok(xml), Ok(heights), Ok(flags)) = (map.read_member("t3Terrain.xml"), map.read_member("t3HeightMap"), map.read_member("t3CellFlags")) else { continue };
        let text = String::from_utf8_lossy(xml.bytes()).into_owned();
        let sets: Vec<&str> = text.split_once("<cliffSetList").and_then(|t| t.1.split_once("</cliffSetList")).map_or(Vec::new(), |t| t.0.split("name=\"").skip(1).filter_map(|t| t.split('"').next()).collect());
        let tiles = text.split_once("tileSet=\"").and_then(|t| t.1.split('"').next()).unwrap_or("?");
        let bytes = heights.bytes();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (w, h) = (word(8), word(12));
        let mask = |x: usize, y: usize| bytes[32 + (y * w + x) * 6 + 4];
        let front = flags.bytes().len() - (w - 1) * (h - 1);
        let flag = |x: usize, y: usize| flags.bytes()[front + y * (w - 1) + x];
        let mut told: BTreeMap<String, usize> = BTreeMap::new();
        for cell in text.split("<cc ").skip(1) {
            let k = |key: &str| cell.split_once(&format!("{key}=\""))?.1.split('"').next()?.parse::<usize>().ok();
            let (Some(i), Some(set)) = (k("i"), k("cid")) else { continue };
            let (x, y) = (2 * (i % ((w - 1) / 2)), 2 * (i / ((w - 1) / 2)));
            let c = [mask(x, y), mask(x + 2, y), mask(x + 2, y + 2), mask(x, y + 2)];
            *told.entry(format!("walls {} {}", sets.get(set).unwrap_or(&"?"), if c.contains(&0) { "PIT" } else { "above" })).or_default() += 1;
        }
        for y in 0..h - 1 {
            for x in 0..w - 1 {
                if [mask(x, y), mask(x + 1, y), mask(x + 1, y + 1), mask(x, y + 1)] == [0; 4] {
                    *told.entry(format!("floor of a pit, flags {}", flag(x, y))).or_default() += 1;
                }
            }
        }
        println!("{name} ({tiles}) {sets:?}\n    {told:?}");
    }
    Ok(())
}
