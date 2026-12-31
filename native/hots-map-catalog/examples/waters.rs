//! `waters CASC_CACHE`: every water (CWater) the installed game has, as the map editor shows it.
fn main() -> Result<(), String> {
    let cache = std::env::args().nth(1).ok_or("CASC_CACHE")?;
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let mut storage = hots_map_catalog::open(&game, std::path::Path::new(&cache))?;
    hots_map_catalog::waters::read(&mut storage)?.iter().for_each(|water| println!("{water:?}"));
    Ok(())
}
