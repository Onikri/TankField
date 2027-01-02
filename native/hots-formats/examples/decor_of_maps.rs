//! Where the game's own maps put their decorations, one line each, for measuring how its pieces are joined: the places alone.
//! decor_of_maps FOLDER > OUT
use hots_formats::stormmap::{parse_placed_objects, PlacedObjectKind};
use hots_game_data::StormMapStorage;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("a folder of maps")?;
    for file in std::fs::read_dir(folder)?.flatten() {
        let path = file.path();
        let Ok(map) = StormMapStorage::open(&path) else { continue };
        let Ok(blob) = map.read_member("Objects") else { continue };
        let Ok(all) = parse_placed_objects(&blob) else { continue };
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        for one in all.iter().filter(|one| one.kind == PlacedObjectKind::Doodad) {
            let [x, y, z] = one.position;
            println!("{name}\t{}\t{}\t{x:.4}\t{y:.4}\t{z:.4}\t{:.5}\t{:.3}\t{:.3}\t{}\t{}", one.object_type, one.variation, one.rotation, one.scale[0], one.scale[2], u8::from(one.height_offset), u8::from(one.height_absolute));
        }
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
