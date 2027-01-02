//! The relief on the small map: the game's command MinimapTerrain ("Включить/выключить отображение рельефа на мини-карте"). Its name and its words
//! are still in the game, and so is the switch in the map's own drawing (0x7ecc60: bit 7 of the map's +0x4b4; without it the pictures of the ground
//! are left out and the sight and the signs stay), but no panel hears of the key any more. So the switch is thrown from here.
use super::{live, screen};
use crate::rt::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const SMALL_MAP: &str = "GameUI/UIContainer/ConsoleUIContainer/MinimapPanel/Minimap";
const SWITCHES: u64 = 0x4b4;
const IS_SHOWN: u32 = 0x80;

/// Whether the client wants it shown.
pub static WANTED: AtomicBool = AtomicBool::new(true);
/// The interface whose map has it switched off.
static mut OFF_IN: u64 = 0;

pub unsafe fn before_a_picture() {
    let (interface, wanted) = (r64(img(screen::INTERFACE)), WANTED.load(Relaxed));
    if !live::ON || interface == 0 || wanted == (OFF_IN != interface) { return }
    let Some(map) = screen::frames(SMALL_MAP).first().copied() else { return };
    let was = r32(map + SWITCHES);
    w32(map + SWITCHES, if wanted { was | IS_SHOWN } else { was & !IS_SHOWN });
    OFF_IN = if wanted { 0 } else { interface };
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
