//! Decorations with all their models, a row for each: `variants STATE_FOLDER CASC_CACHE SHEET.png NAME…`. The names' beginnings may be left out.
use hots_map_catalog::{load, preview::Studio};
use image::{Rgba, RgbaImage};

fn main() -> Result<(), String> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let [state, cache, sheet, names @ ..] = &all[..] else { return Err("STATE CASC_CACHE SHEET.png NAME…".into()) };
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let catalog = load(&game, state.as_ref(), cache.as_ref())?;
    let mut studio = Studio::new(&game, cache.as_ref())?;
    const SIDE: u32 = 120;
    const ROW: usize = 16;
    let mut out = RgbaImage::from_pixel(SIDE * ROW as u32, SIDE * names.len() as u32, Rgba([38, 40, 46, 255]));
    for (row, name) in names.iter().enumerate() {
        let is_it = |full: &str| [name.clone(), format!("Storm_Doodad_{name}"), format!("Storm_Doodad_KingsCrest_{name}")].iter().any(|one| one.eq_ignore_ascii_case(full));
        let Some(entry) = catalog.entries.iter().find(|entry| is_it(&entry.name)) else { println!("{row} {name}: none"); continue };
        let size = |k: usize| entry.variants.get(k).and_then(|variant| variant.size()).map_or(String::new(), |[x, y, z]| format!("{x:.1}x{y:.1}x{z:.1}"));
        println!("{row} {} | {} | {} | {}", entry.name, entry.label, entry.variants.len(), (0..entry.variants.len().min(ROW)).map(|k| format!("{}={}", entry.variants[k].number, size(k))).collect::<Vec<_>>().join(" "));
        for (k, variant) in entry.variants.iter().take(ROW).enumerate() {
            match studio.render(&variant.path, 0.79, SIDE) {
                Ok(pixels) => image::imageops::overlay(&mut out, &pixels, i64::from(k as u32 * SIDE), i64::from(row as u32 * SIDE)),
                Err(why) => println!("   {k}: {why}"),
            }
        }
    }
    out.save(sheet).map_err(|why| why.to_string())
}
