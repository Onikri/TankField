fn main() -> Result<(), String> {
    let game = hots_game_data::discover_installation().map_err(|e| e.to_string())?;
    let state = std::env::args_os().nth(1).ok_or("state directory")?;
    let state = std::path::Path::new(&state);
    let cache = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| state.join("cache/casc-index"));
    let catalog = hots_map_catalog::load(&game, state, &cache)?;
    println!("{} {:?}", game.build().version, catalog.counts);
    println!(
        "{} variants, {} issues",
        catalog
            .entries
            .iter()
            .map(|e| e.variants.len())
            .sum::<usize>(),
        catalog.issues.len()
    );
    for issue in &catalog.issues {
        println!("{issue}");
    }
    for entry in catalog
        .entries
        .iter()
        .filter(|e| e.name.contains("MineTracks") || e.name.contains("IronFence") || e.unseen)
    {
        println!(
            "{} {} {} {} {:?}",
            entry.name,
            entry.label,
            entry.model,
            entry.variants.len(),
            entry.variants[0].size()
        );
    }
    Ok(())
}
