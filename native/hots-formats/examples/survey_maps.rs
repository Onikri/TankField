//! What the game's maps are made of: their dependencies and members, read from every map of a folder.
use hots_game_data::StormMapStorage;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<_> = std::fs::read_dir(std::env::args().nth(1).ok_or("a folder")?)?.filter_map(|f| Some(f.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stormmap"))).collect();
    files.sort();
    let members = std::env::args().nth(2);
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let map = StormMapStorage::open(&path)?;
        let header = map.read_member("DocumentHeader")?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).split(|c: char| c.is_control()).filter(|s| s.to_lowercase().contains("mod")).collect::<Vec<_>>().join(" | ");
        let printable = format!("HEADER {} INFO {}", text(header.bytes()), map.read_member("DocumentInfo").map(|m| text(m.bytes())).unwrap_or_default());
        let _ = &printable; println!("{name}");
        let script = String::from_utf8_lossy(map.read_member("MapScript.galaxy")?.bytes()).into_owned();
        for l in script.lines().map(str::trim).filter(|l| ["mAPMapImage", "mAPMapSoundtrack[0]", "RegionFromId", "PointFromId", "PlayerStart", "StartLoc"].iter().any(|k| l.contains(k))).take(if name.contains("Trial") { 40 } else { 4 }) { println!("   S {}", l.chars().take(150).collect::<String>()) }
        let names = String::from_utf8_lossy(map.read_member("(listfile)")?.bytes()).into_owned();
        println!("   M {}", names.lines().filter(|n| n.to_lowercase().contains("minimap")).collect::<Vec<_>>().join(" | "));
        if members.as_deref().is_some_and(|m| name.contains(m)) { println!("{}", String::from_utf8_lossy(map.read_member("(listfile)")?.bytes())) }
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
