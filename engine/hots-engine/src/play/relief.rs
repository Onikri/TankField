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
