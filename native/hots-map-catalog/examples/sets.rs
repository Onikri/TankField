//! The sets of ground textures a map of one's own can have: `sets CASC_CACHE`
fn main() -> Result<(), String> {
    let cache = std::env::args().nth(1).ok_or("CASC_CACHE")?;
    let game = hots_game_data::discover_installation().map_err(|why| why.to_string())?;
    for set in hots_map_catalog::grounds::sets(&mut hots_map_catalog::open(&game, cache.as_ref())?)? {
        println!("{} «{}» light {}\n    {}", set.name, set.label, set.light, set.textures.iter().zip(set.stuffs).map(|(name, stuff)| format!("{name} ({stuff})")).collect::<Vec<_>>().join(", "));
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
