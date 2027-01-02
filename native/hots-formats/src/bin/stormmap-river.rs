//! Writes the river map (`hots_formats::arena_river`): `stormmap-river OUT [--zoo LIST] [--numbers A,B]`. With LIST, rows of the models it names on flat
//! ground instead: a line each, the name, how many files it has, the size.
use hots_formats::arena_river::{members, River};
use hots_formats::mpq_write::archive;
use std::{error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    const USAGE: &str = "stormmap-river OUT [--zoo LIST] [--numbers A,B]";
    let mut args = std::env::args().skip(1);
    let output = args.next().filter(|a| !a.starts_with('-')).ok_or(USAGE)?;
    let mut river = River::default();
    while let Some(arg) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match arg.as_str() {
            "--zoo" => {
                for line in fs::read_to_string(value)?.lines().filter(|l| !l.trim().is_empty()) {
                    let mut words = line.split_whitespace();
                    let mut word = || words.next().ok_or(USAGE);
                    river.zoo.push((word()?.to_owned(), word()?.parse()?, word()?.parse()?));
                }
            }
            "--numbers" => {
                let (a, b) = value.split_once(',').ok_or(USAGE)?;
                river.numbers = [a.parse()?, b.parse()?];
            }
            _ => return Err(USAGE.into()),
        }
    }
    let all = members(&river);
    let count = all.len();
    let bytes = archive(&[], &all);
    fs::write(&output, &bytes)?;
    println!("{count} members, {} bytes", bytes.len());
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
