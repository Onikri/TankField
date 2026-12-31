//! All the ground's textures on one sheet: `grounds STATE_FOLDER CASC_CACHE SHEET.png`
use hots_map_catalog::grounds;

fn main() -> Result<(), String> {
    let all: Vec<_> = std::env::args().skip(1).collect();
    let [cache, sheet] = &all[..] else { return Err("CASC_CACHE SHEET.png".into()) };
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    let mut storage = hots_map_catalog::open(&game, std::path::Path::new(cache))?;
    let begun = std::time::Instant::now();
    let grounds = grounds::read(&mut storage)?;
    println!("{} textures, {:?}", grounds.len(), begun.elapsed());
    const SIDE: usize = 128;
    const ROW: usize = 16;
    let mut picture = image::RgbImage::new((SIDE * ROW) as u32, (SIDE * grounds.len().div_ceil(ROW)) as u32);
    let begun = std::time::Instant::now();
    for (k, ground) in grounds.iter().enumerate() {
        println!("{k:3} {} | {} | {}", ground.name, ground.label, ground.stuff);
        for (n, pixel) in grounds::picture(&storage, &ground.picture, SIDE)?.into_iter().enumerate() {
            picture.put_pixel((k % ROW * SIDE + n % SIDE) as u32, (k / ROW * SIDE + n / SIDE) as u32, image::Rgb(pixel));
        }
    }
    println!("{:?}", begun.elapsed());
    picture.save(sheet).map_err(|why| why.to_string())
}
