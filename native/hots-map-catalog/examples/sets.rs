//! The sets of ground textures a map of one's own can have: `sets CASC_CACHE`
fn main() -> Result<(), String> {
    let cache = std::env::args().nth(1).ok_or("CASC_CACHE")?;
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    for set in hots_map_catalog::grounds::sets(&mut hots_map_catalog::open(&game, cache.as_ref())?)? {
        println!("{} «{}» light {}\n    {}", set.name, set.label, set.light, set.textures.iter().zip(set.stuffs).map(|(name, stuff)| format!("{name} ({stuff})")).collect::<Vec<_>>().join(", "));
    }
    Ok(())
}
