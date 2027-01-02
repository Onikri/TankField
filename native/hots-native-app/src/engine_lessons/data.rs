//! Questions to the game's data, for threads that can wait for an answer. An answer takes a picture's time however many are asked at once,
//! so they are asked in bundles.
use crate::engine_ui::Button;
use hots_play::play::surface::look::{Answer, Ask};
use hots_play::play::surface::Shared;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// c_gameCatalog... (galaxy-abi-98785.json)
pub const ABILITIES: u32 = 0;
pub const BEHAVIORS: u32 = 13;
pub const BUTTONS: u32 = 16;
pub const EFFECTS: u32 = 29;
pub const UNITS: u32 = 83;
pub const VALIDATORS: u32 = 86;

/// The answers in the order of the questions.
pub fn all(shared: &Shared, asks: Vec<Ask>) -> Option<Vec<Answer>> {
    let since = Instant::now();
    let asks: Vec<u64> = asks.into_iter().map(|ask| shared.talk.ask(ask)).collect();
    asks.into_iter()
        .map(|ask| loop {
            match shared.talk.told(ask) {
                Some(answer) => return Some(answer),
                None if since.elapsed() > Duration::from_secs(30) => return None,
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        })
        .collect()
}
fn texts(answers: Vec<Answer>) -> Vec<String> {
    answers
        .into_iter()
        .map(|answer| match answer {
            Answer::Text(text) => text,
            Answer::Number(number) => number.to_string(),
            _ => String::new(),
        })
        .collect()
}

/// One entry of the data: its fields, asked once in the client's life (the data of a build does not change).
pub struct Data<'a> {
    pub shared: &'a Shared,
}
type Known = HashMap<(u32, String, String), String>;
fn known() -> &'static Mutex<Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN.get_or_init(Default::default)
}
impl Data<'_> {
    /// "class": the entry's class; "NAME#": how many values the field has; else the field's value.
    pub fn ask(&self, catalog: u32, entry: &str, fields: &[String]) -> Option<Vec<String>> {
        let key = |field: &String| (catalog, entry.to_owned(), field.clone());
        let missing: Vec<String> = {
            let known = known().lock().unwrap_or_else(|e| e.into_inner());
            fields.iter().filter(|field| !known.contains_key(&key(field))).cloned().collect()
        };
        if !missing.is_empty() {
            let asks = missing.iter().map(|field| match field.strip_suffix('#') {
                _ if field == "class" => Ask::Class(catalog, entry.to_owned()),
                Some(name) => Ask::Count(catalog, entry.to_owned(), name.to_owned()),
                None => Ask::Field(catalog, entry.to_owned(), field.clone()),
            });
            let told = texts(all(self.shared, asks.collect())?);
            let mut known = known().lock().unwrap_or_else(|e| e.into_inner());
            for (field, value) in missing.iter().zip(told) {
                known.insert(key(field), value);
            }
        }
        let known = known().lock().unwrap_or_else(|e| e.into_inner());
        Some(fields.iter().map(|field| known.get(&key(field)).cloned().unwrap_or_default()).collect())
    }
    /// All values of the array fields, one list for each. `part`: what of an element, like ".Effect".
    pub fn lists(&self, catalog: u32, entry: &str, fields: &[(&str, &str)]) -> Option<Vec<Vec<String>>> {
        let counts = self.ask(catalog, entry, &fields.iter().map(|(name, _)| format!("{name}#")).collect::<Vec<_>>())?;
        let counts: Vec<usize> = counts.iter().map(|n| n.parse::<usize>().unwrap_or(0).min(256)).collect();
        let names: Vec<String> = fields.iter().zip(&counts).flat_map(|((name, part), n)| (0..*n).map(move |k| format!("{name}[{k}]{part}"))).collect();
        let mut told = self.ask(catalog, entry, &names)?.into_iter();
        Some(counts.iter().map(|n| told.by_ref().take(*n).collect()).collect())
    }
}

/// The command card of a unit: its buttons with an ability behind them.
pub fn card(data: &Data, unit: &str) -> Option<Vec<Button>> {
    const LAYOUT: &str = "CardLayouts[0].LayoutButtons";
    let parts = data.lists(UNITS, unit, &[(LAYOUT, ".Slot"), (LAYOUT, ".Face"), (LAYOUT, ".AbilCmd")])?;
    let mut card = Vec::new();
    for ((slot, face), command) in parts[0].iter().zip(&parts[1]).zip(&parts[2]) {
        let (ability, index) = command.split_once(',').unwrap_or((command, "0"));
        if !ability.is_empty() {
            card.push(Button { slot: slot.clone(), face: face.clone(), icon: String::new(), name: String::new(), ability: ability.to_owned(), index: index.trim().parse().unwrap_or(0), aims: false, drawn: false });
        }
    }
    Some(card)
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
