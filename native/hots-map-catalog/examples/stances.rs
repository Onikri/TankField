//! What each animation of a model takes, against the whole model's bounds: `stances STATE CACHE [WORD]`; without the word only a count of all models.
use hots_formats::M3Document;
fn main() -> Result<(), String> {
    let game = hots_game_data::discover_installation().map_err(|e| e.to_string())?;
    let mut args = std::env::args_os().skip(1);
    let (state, cache) = (std::path::PathBuf::from(args.next().ok_or("state")?), std::path::PathBuf::from(args.next().ok_or("cache")?));
    let word = args.next().map(|w| w.to_string_lossy().into_owned());
    let catalog = hots_map_catalog::load(&game, &state, &cache)?;
    let storage = hots_map_catalog::open(&game, &cache)?;
    let (mut all, mut without, mut same, mut stands) = (0, 0, 0, 0);
    let mut seen = std::collections::HashSet::new();
    for entry in &catalog.entries {
        for v in entry.variants.iter().filter(|v| !v.path.is_empty() && seen.insert(v.path.clone())) {
            if word.as_ref().is_some_and(|w| !v.path.contains(w.as_str())) { continue }
            let Ok(blob) = storage.open_virtual(&v.path) else { continue };
            let doc = M3Document::parse(blob).map_err(|e| e.to_string())?;
            let model = doc.model_view().map_err(|e| e.to_string())?;
            let list = doc.view(model.sequences).map_err(|e| e.to_string())?;
            all += 1;
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            let mut has = false;
            for k in 0..list.meta.count as usize {
                let one = list.entry(k).map_err(|e| e.to_string())?;
                let word32 = |at: usize| u32::from_le_bytes(one[at..at + 4].try_into().unwrap());
                let name = doc.section(hots_formats::SectionIndex(word32(12))).map_err(|e| e.to_string())?;
                let name = String::from_utf8_lossy(name).trim_end_matches(|c: char| c == '\0' || c as u32 == 0xfffd).to_owned();
                let of: Vec<f32> = (0..7).map(|i| f32::from_bits(word32(52 + 4 * i))).collect();
                for i in 0..3 { lo[i] = lo[i].min(of[i]); hi[i] = hi[i].max(of[3 + i]); }
                has |= name.starts_with("Stand");
                if word.is_some() { println!("{} v{} {name}: {of:?}", v.path.rsplit('/').next().unwrap_or(""), list.meta.version); }
            }
            stands += usize::from(has);
            without += usize::from(list.meta.count == 0);
            if let Some(b) = v.bounds.filter(|_| list.meta.count > 0) {
                same += usize::from((0..3).all(|i| (b[0][i] - lo[i]).abs() < 0.02 && (b[1][i] - hi[i]).abs() < 0.02));
            }
        }
    }
    println!("models {all}, without animations {without}, with a Stand {stands}, the whole bounds are the union of the animations' {same}");
    Ok(())
}
