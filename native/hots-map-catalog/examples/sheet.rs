use hots_map_catalog::{load, preview::Studio};
use image::{Rgba, RgbaImage};

fn main() -> Result<(), String> {
    let game = hots_game_data::discover_installation().map_err(|e| e.to_string())?;
    let state = std::env::args_os().nth(1).ok_or("state directory")?;
    let state = std::path::Path::new(&state);
    let cache = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| state.join("cache/casc-index"));
    let catalog = load(&game, state, &cache)?;
    let mut studio = Studio::new(&game, &cache)?;
    let mut sheet = RgbaImage::from_pixel(1200, 800, Rgba([38, 40, 46, 255]));
    let sample = std::env::args().skip(3).collect::<Vec<_>>();
    let mut failed = Vec::new();
    for (i, query) in sample.iter().take(24).enumerate() {
        // a model by its own path, whatever the catalogue thinks of it
        if query.ends_with(".m3") {
            match studio.render(query, 0.79, 200) {
                Ok(pixels) => image::imageops::overlay(&mut sheet, &pixels, (i % 6 * 200) as i64, (i / 6 * 200) as i64),
                Err(why) => failed.push(format!("{query} {why}")),
            }
            continue;
        }
        let (name, variant) = query.split_once(':').unwrap_or((query, "0"));
        let Some(entry) = catalog
            .entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name))
        else {
            failed.push(format!("{query} missing"));
            continue;
        };
        let Some(model) = entry.variants.get(variant.parse::<usize>().unwrap_or(0)) else {
            failed.push(format!("{query} missing variation"));
            continue;
        };
        match studio.render(&model.path, 0.79, 200) {
            Ok(pixels) => {
                println!("{i} {query} {}", model.path);
                image::imageops::overlay(
                    &mut sheet,
                    &pixels,
                    (i % 6 * 200) as i64,
                    (i / 6 * 200) as i64,
                );
            }
            Err(why) => failed.push(format!("{query} {why}")),
        }
    }
    sheet
        .save(state.join("sheet.png"))
        .map_err(|why| why.to_string())?;
    for why in failed {
        println!("FAILED {why}");
    }
    Ok(())
}
