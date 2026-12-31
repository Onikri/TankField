//! The packages a replay's match was opened with (no names of players are printed).
use hots_formats::stormreplay::{ReplaySchema, StormReplay};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let schema: ReplaySchema = serde_json::from_slice(&std::fs::read(args.next().ok_or("schema")?)?)?;
    for path in args {
        let r = StormReplay::open(&path, &schema, hots_formats::stormreplay::SchemaPolicy::CompatibilityProbe)?;
        let handles: Vec<String> = r.details["m_cacheHandles"].as_array().into_iter().flatten().map(|h| h.to_string().chars().take(60).collect()).collect(); println!("{}\n  sum {:x} blizzard {}\n  mods {}\n  handles {}", r.details["m_title"], r.init_data["m_syncLobbyState"]["m_gameDescription"]["m_modFileSyncChecksum"].as_u64().unwrap_or(0), r.details["m_isBlizzardMap"], r.details["m_modPaths"], handles.len());
    }
    Ok(())
}
