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

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
