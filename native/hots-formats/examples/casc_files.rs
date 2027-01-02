//! Files of the game's storage whose path has one of the words (lower case), written into a folder: `casc_files STORAGE FOLDER WORD...`
use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let storage = hots_game_data::LogicalCascStorage::open(&args[0])?;
    for file in storage.enumerate()? {
        let path = file.logical_path.as_str().replace('\\', "/");
        if !args[2..].iter().any(|w| path.to_lowercase().contains(w)) { continue }
        println!("{path}"); if args[1] == "-" { continue }
        let to = std::path::Path::new(&args[1]).join(path.replace([':', '/'], "_"));
        let mut bytes = Vec::new();
        match storage.open_file(file.logical_path.as_str()).map(|mut f| f.read_to_end(&mut bytes)) { Ok(Ok(_)) => std::fs::write(to, bytes)?, e => println!("  {:?}", e.err()) }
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
