use hots_formats::stormmap::parse_placed_objects;
use hots_game_data::StormMapStorage;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let map_path = arguments
        .next()
        .ok_or("usage: stormmap-objects <map.stormmap> [case-insensitive filter]")?;
    let map = StormMapStorage::open(&map_path)?;
    let requested = arguments.next().unwrap_or_default();
    if requested == "--list" {
        let list = map.read_member("(listfile)")?;
        print!("{}", String::from_utf8_lossy(list.bytes()));
        return Ok(());
    }
    if let Some(member) = requested.strip_prefix("--member=") {
        let blob = map.read_member(member)?;
        print!("{}", String::from_utf8_lossy(blob.bytes()));
        return Ok(());
    }
    if let Some(spec) = requested.strip_prefix("--dump-member=") {
        let (member, output) = spec
            .split_once('|')
            .ok_or("--dump-member expects MEMBER|OUTPUT_PATH")?;
        let blob = map.read_member(member)?;
        std::fs::write(output, blob.bytes())?;
        println!("member={member}\tbytes={}\toutput={output}", blob.len());
        return Ok(());
    }
    let filter = requested.to_ascii_lowercase();
    let objects = parse_placed_objects(&map.read_member("Objects")?)?;
    println!("map={map_path}\nobjects={}", objects.len());
    for object in objects.iter().filter(|object| {
        filter.is_empty()
            || object.name.to_ascii_lowercase().contains(&filter)
            || object.object_type.to_ascii_lowercase().contains(&filter)
    }) {
        println!(
            "id={}\tkind={:?}\tname={}\ttype={}\tposition={:?}\trotation={:.6}\tscale={:?}\tvariation={}\tplayer={}\tteam_color={}\thidden={}\tno_create={}\theight_offset={}\theight_absolute={}",
            object.id,
            object.kind,
            object.name,
            object.object_type,
            object.position,
            object.rotation,
            object.scale,
            object.variation,
            object.player,
            object.team_color,
            object.hidden,
            object.no_create,
            object.height_offset,
            object.height_absolute,
        );
    }
    Ok(())
}
