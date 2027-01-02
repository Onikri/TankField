//! The report: numbers of the ten players and of the two sides, moments, curves, and what could not be told and why. Every number says of
//! itself what it is, so whoever shows it (the client, a table) needs no list of its own.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Module { #[default] Macro, Vision, Fights, Mechanics, Space, Tempo, Mind, After, Buttons, Verdict }
impl Module {
    pub const ALL: [Module; 10] = [Module::Macro, Module::Vision, Module::Fights, Module::Mechanics, Module::Space, Module::Tempo, Module::Mind, Module::After, Module::Buttons, Module::Verdict];
    pub fn title(self) -> &'static str {
        match self { Self::Macro => "Карта и опыт", Self::Vision => "Обзор", Self::Fights => "Бои", Self::Mechanics => "Механика", Self::Space => "Позиции", Self::Tempo => "Темп", Self::Mind => "Управление", Self::After => "После боя", Self::Buttons => "Кнопки", Self::Verdict => "Итог" }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit { #[default] Count, Percent, Seconds, Milliseconds, PerMinute, Points, Cells, Degrees }
/// Which way is good.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Better { #[default] Neither, More, Less }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Metric {
    pub id: String, pub module: Module, pub title: String,
    /// How it is counted, in a sentence.
    pub about: String,
    pub unit: Unit, pub better: Better,
    /// By place; empty: it is about sides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub players: Vec<Option<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub teams: Vec<Option<f64>>,
    /// Of the number that say most about a match.
    #[serde(default)] pub main: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Moment {
    pub id: String, pub module: Module, pub at: u32, pub until: u32,
    /// 1 or 2; 0: about both.
    pub team: u8,
    pub players: Vec<u8>, pub place: Option<[f32; 2]>, pub title: String, pub detail: String,
    /// The larger, the more it cost; moments of one kind are compared by it.
    pub weight: f64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub values: BTreeMap<String, f64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Series { pub id: String, pub module: Module, pub title: String, pub unit: Unit, pub every: u32, pub first: u32, pub values: Vec<f32> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Heat { pub id: String, pub title: String, pub team: u8, pub at: u32, pub samples: u32, /// 64 x 64, rows from below, of 4 x 4 cells: in what share of the samples (0..=255)
    pub cells: Vec<u8> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Player { pub place: u8, pub team: u8, pub hero: String, pub unit: String, pub role: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Missing { pub module: Module, pub what: String, pub why: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fight { pub from: u32, pub until: u32, pub place: [f32; 2], pub players: Vec<u8>, pub deaths: [u32; 2], pub damage: [f64; 2], pub focus: [Option<f64>; 2], pub winner: u8, pub large: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub version: u32, pub map: String, pub gates: u32, pub end: u32, pub winner: u8, pub players: Vec<Player>, pub objectives: Vec<(u32, String)>,
    /// What the modules were told to use where neither the game nor the match says it.
    pub settings: BTreeMap<String, f64>,
    pub metrics: Vec<Metric>, pub fights: Vec<Fight>, pub moments: Vec<Moment>, pub series: Vec<Series>, pub heats: Vec<Heat>, pub talents: Vec<Talent>, pub missing: Vec<Missing>,
    /// What the fights gave after themselves; the ultimates and the buttons that went wrong; ultimates that had their moment and were not pressed.
    #[serde(default)] pub worth: Vec<crate::i_after::Worth>, #[serde(default)] pub presses: Vec<crate::j_buttons::Press>, #[serde(default)] pub missed_presses: Vec<crate::j_buttons::Missed>,
    /// Every camp a side took, in the order of time.
    #[serde(default)] pub camps: Vec<crate::camps::Camp>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Talent { pub player: u8, pub talent: String, pub damage: f64, pub heal: f64 }

pub struct Outline { pub id: &'static str, pub title: &'static str, pub about: &'static str, pub unit: Unit, pub better: Better, pub main: bool }
impl Report {
    pub fn players(&mut self, module: Module, o: Outline, of: impl FnMut(u8) -> Option<f64>) { let players = (1..=10).map(of).map(|v| v.map(round)).collect(); self.metrics.push(Metric { players, ..made(module, o) }) }
    pub fn teams(&mut self, module: Module, o: Outline, of: impl FnMut(u8) -> Option<f64>) { let teams = (0..2).map(of).map(|v| v.map(round)).collect(); self.metrics.push(Metric { teams, ..made(module, o) }) }
    pub fn miss(&mut self, module: Module, what: &str, why: &str) { self.missing.push(Missing { module, what: what.into(), why: why.into() }) }
    pub fn metric(&self, id: &str) -> Option<&Metric> { self.metrics.iter().find(|m| m.id == id) }
    pub fn clock(&self, tick: u32) -> String { clock(tick, self.gates) }
}
fn made(module: Module, o: Outline) -> Metric { Metric { id: o.id.into(), module, title: o.title.into(), about: o.about.into(), unit: o.unit, better: o.better, main: o.main, ..Metric::default() } }
/// A report says no more digits than mean something; it is the same text every time.
pub fn round(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }
pub fn clock(tick: u32, gates: u32) -> String { let s = (tick as i64 - gates as i64).div_euclid(16); format!("{}{}:{:02}", if s < 0 { "-" } else { "" }, s.abs() / 60, s.abs() % 60) }
pub fn percent(part: f64, whole: f64) -> Option<f64> { (whole > 0.0).then(|| 100.0 * part / whole) }
pub fn mean(all: &[f64]) -> Option<f64> { (!all.is_empty()).then(|| all.iter().sum::<f64>() / all.len() as f64) }
pub fn median(all: &[f64]) -> Option<f64> { let mut a = all.to_vec(); a.sort_by(f64::total_cmp); (!a.is_empty()).then(|| (a[(a.len() - 1) / 2] + a[a.len() / 2]) / 2.0) }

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
