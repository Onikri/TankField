//! Files of the game's storage whose path has one of the words (lower case), written into a folder: `casc_files STORAGE FOLDER WORD...`
use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let storage = hots_game_data::LogicalCascStorage::open(&args[0])?;
    for file in storage.enumerate()? {
        let path = file.logical_path.as_str().replace('\\', "/");
        if !args[2..].iter().any(|w| path.to_lowercase().contains(w)) { continue }
        println!("{path}"); if args[1] == "-" { continue }
        let to = std::path::Path::new(&args[1]).join(path.replace([':', '/'], "_"));
        let mut bytes = Vec::new();
        match storage.open_file(file.logical_path.as_str()).map(|mut f| f.read_to_end(&mut bytes)) { Ok(Ok(_)) => std::fs::write(to, bytes)?, e => println!("  {:?}", e.err()) }
    }
    Ok(())
}
