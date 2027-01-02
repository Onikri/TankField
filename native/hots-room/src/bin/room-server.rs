//! room-server [--listen 0.0.0.0:7777] [--host NAME:PORT] [--data FOLDER] [--rooms N] [--pass-file FILE] [--teams]
//! `--teams`: teams and their matches live here too, in FOLDER/teams.
//! Prints the address the clients are given.
use hots_room::{
    invite::Invite,
    server::{listen, Identity, Rules},
};
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|k| args.get(k + 1).cloned());
    let at = option("--listen").unwrap_or("0.0.0.0:7777".into());
    let data = std::path::PathBuf::from(option("--data").unwrap_or("room-data".into()));
    let identity = Identity::of(&data)?;
    let mut rules = Rules::default();
    if let Some(n) = option("--rooms") {
        rules.rooms = n.parse()?;
    }
    if let Some(file) = option("--pass-file") {
        rules.pass = std::fs::read_to_string(file)?.trim().to_owned();
    }
    if args.iter().any(|a| a == "--teams") {
        rules.teams = Some(hots_room::team::desk::Rules::of(data.join("teams"), rules.pass.clone()));
    }
    let server = Invite { host: option("--host").unwrap_or(at.clone()), code: String::new(), print: identity.fingerprint() };
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async {
        let endpoint = listen(at.parse()?, identity, rules)?;
        println!("server {server}");
        let _ = tokio::signal::ctrl_c().await;
        endpoint.close(0u32.into(), b"");
        endpoint.wait_idle().await;
        Ok(())
    })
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
