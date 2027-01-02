//! Writes our own test arena (`hots_formats::arena`) as a `.stormmap`.
use hots_formats::{arena, mpq_write::archive};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("stormmap-arena OUT [--samples] [--numbers A,B] [--without MEMBER]...")?;
    let mut arena = arena::Arena { samples: args.iter().any(|a| a == "--samples"), ..Default::default() };
    if let Some(k) = args.iter().position(|a| a == "--numbers") {
        let (a, b) = args[k + 1].split_once(',').ok_or("two numbers")?;
        arena.numbers = [a.parse()?, b.parse()?];
    }
    let without: Vec<&String> = args.iter().enumerate().filter(|(k, _)| *k > 0 && args[k - 1] == "--without").map(|(_, a)| a).collect();
    let mut members = arena::members(&arena);
    members.retain(|m| !without.iter().any(|w| w.eq_ignore_ascii_case(&m.name)));
    std::fs::write(out, archive(&[], &members))?;
    println!("{} members, {} bytes", members.len(), std::fs::metadata(out)?.len());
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
