//! Standalone metadata/plan inspector for a real Base98785 `.StormReplay`.
//!
//! Run from `.codex-local/port/host_work/bootstrap` (or with `HOTS_REPO_ROOT`):
//!   cargo run --example inspect
//!   cargo run --example inspect -- "path/to/replay.StormReplay"
//!   cargo run --example inspect -- --full
//!
//! No snapshot, no Python host, no engine process is started. Only the
//! replay archive and the map/dependency blobs in the Battle.net cache are read.

use hots_bootstrap::*;
use hots_formats::stormreplay::SchemaPolicy;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut full = false;
    let mut schema = default_schema_path();
    let mut replay = repo_root().join(".codex-local/sim-host/replay_join.StormReplay");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--full" => full = true,
            "--schema" => {
                schema = PathBuf::from(args.next().ok_or("--schema needs a path")?);
            }
            _ => replay = PathBuf::from(arg),
        }
    }
    let bundle = MatchBundle::open(&replay, &schema, None, SchemaPolicy::CompatibilityProbe)?;
    let meta = &bundle.metadata;
    println!("replay: {}", meta.replay_path);
    println!(
        "build={} protocol={} data_build={:?} loops={} schema={} players={} map={}x{} tile={}",
        meta.build,
        meta.protocol_build,
        meta.data_build,
        meta.game_loops,
        meta.schema_build,
        meta.players.len(),
        meta.map.as_ref().map_or(0, |m| m.size[0]),
        meta.map.as_ref().map_or(0, |m| m.size[1]),
        meta.map.as_ref().map_or("?", |m| m.tile_set.as_str()),
    );
    println!(
        "map_title={:?} cache_handles={} exists={} loop0_events={} loop0_leaves={:?} sync_points={}",
        meta.map_title,
        meta.cache_handles.len(),
        meta.cache_handles.iter().filter(|h| h.exists).count(),
        meta.loop_zero.events,
        meta.loop_zero.user_leaves,
        meta.sync_points,
    );
    for player in &meta.players {
        println!(
            "player[{}] name={:?} hero={:?} team={:?} user={:?} slot={:?} lobby_player={:?}",
            player.list_index,
            player.name,
            player.hero,
            player.team,
            player.user_id,
            player.slot,
            player.lobby_player_index,
        );
    }
    if full {
        println!("--- init plan ---");
        println!("{}", serde_json::to_string_pretty(&memory_init_plan())?);
        println!("--- crc words ---");
        for row in crc_words_status() {
            if row.status != "computed" {
                println!(
                    "{} {} status={} hasher={} blocker={:?} note={}",
                    row.offset_hex, row.name, row.status, row.hasher_rva, row.blocker_rva, row.note
                );
            }
        }
        println!("total words={}", crc_word_count());
    } else {
        println!("--- metadata json (use --full for init plan and CRC status) ---");
        println!("{}", serde_json::to_string_pretty(meta)?);
    }
    Ok(())
}
