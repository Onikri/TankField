use hots_game_data::{discover_installation, locate_stormmap, StormMapStorage};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let install = discover_installation()?;
    let mut args = env::args().skip(1);
    let requested = args
        .next()
        .unwrap_or_else(|| "Cursed.Hollow.stormmap".to_owned());
    let requested_path = PathBuf::from(&requested);
    let path = if requested_path.is_file() {
        requested_path
    } else {
        locate_stormmap(install.root(), &requested)?
    };
    let map = StormMapStorage::open(&path)?;
    println!("StormMap: {}", map.path().display());

    if let Some(member) = args.next() {
        let blob = map.read_member(&member)?;
        println!("{member}: {} bytes sha256={:?}", blob.len(), blob.id());
        if let Some(output) = args.next() {
            let output = PathBuf::from(output);
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&output, blob.bytes())?;
            println!("written={}", output.display());
        }
        return Ok(());
    }

    for member in [
        "MapInfo",
        "t3Terrain.xml",
        "t3HeightMap",
        "t3TextureMasks",
        "t3Water",
        "Objects",
    ] {
        let blob = map.read_member(member)?;
        println!("{member}: {} bytes sha256={:?}", blob.len(), blob.id());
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
