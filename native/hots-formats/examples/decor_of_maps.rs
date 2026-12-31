//! Where the game's own maps put their decorations, one line each, for measuring how its pieces are joined: the places alone.
//! decor_of_maps FOLDER > OUT
use hots_formats::stormmap::{parse_placed_objects, PlacedObjectKind};
use hots_game_data::StormMapStorage;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("a folder of maps")?;
    for file in std::fs::read_dir(folder)?.flatten() {
        let path = file.path();
        let Ok(map) = StormMapStorage::open(&path) else { continue };
        let Ok(blob) = map.read_member("Objects") else { continue };
        let Ok(all) = parse_placed_objects(&blob) else { continue };
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        for one in all.iter().filter(|one| one.kind == PlacedObjectKind::Doodad) {
            let [x, y, z] = one.position;
            println!("{name}\t{}\t{}\t{x:.4}\t{y:.4}\t{z:.4}\t{:.5}\t{:.3}\t{:.3}\t{}\t{}", one.object_type, one.variation, one.rotation, one.scale[0], one.scale[2], u8::from(one.height_offset), u8::from(one.height_absolute));
        }
    }
    Ok(())
}
