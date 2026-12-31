use hots_game_data::{discover_installation, locate_stormmap, StormMapStorage};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let install = discover_installation()?;
    let mut args = env::args().skip(1);
    let requested = args
        .next()
        .unwrap_or_else(|| "Cursed.Hollow.stormmap".to_owned());
    let requested_path = PathBuf::from(&requested);
    let path = if requested_path.is_file() {
        requested_path
    } else {
        locate_stormmap(install.root(), &requested)?
    };
    let map = StormMapStorage::open(&path)?;
    println!("StormMap: {}", map.path().display());

    if let Some(member) = args.next() {
        let blob = map.read_member(&member)?;
        println!("{member}: {} bytes sha256={:?}", blob.len(), blob.id());
        if let Some(output) = args.next() {
            let output = PathBuf::from(output);
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&output, blob.bytes())?;
            println!("written={}", output.display());
        }
        return Ok(());
    }

    for member in [
        "MapInfo",
        "t3Terrain.xml",
        "t3HeightMap",
        "t3TextureMasks",
        "t3Water",
        "Objects",
    ] {
        let blob = map.read_member(member)?;
        println!("{member}: {} bytes sha256={:?}", blob.len(), blob.id());
    }
    Ok(())
}
