fn main() -> Result<(), String> {
    let game = hots_game_data::discover_installation().map_err(|e| e.to_string())?;
    let state = std::env::args_os().nth(1).ok_or("state directory")?;
    let state = std::path::Path::new(&state);
    let cache = std::env::args_os()
        .nth(2)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| state.join("cache/casc-index"));
    let catalog = hots_map_catalog::load(&game, state, &cache)?;
    println!("{} {:?}", game.build().version, catalog.counts);
    println!(
        "{} variants, {} issues",
        catalog
            .entries
            .iter()
            .map(|e| e.variants.len())
            .sum::<usize>(),
        catalog.issues.len()
    );
    for issue in &catalog.issues {
        println!("{issue}");
    }
    for entry in catalog
        .entries
        .iter()
        .filter(|e| e.name.contains("MineTracks") || e.name.contains("IronFence") || e.unseen)
    {
        println!(
            "{} {} {} {} {:?}",
            entry.name,
            entry.label,
            entry.model,
            entry.variants.len(),
            entry.variants[0].size()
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
