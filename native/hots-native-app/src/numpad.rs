//! The numeric pad has keys of its own in the game: it goes by Windows' number of a key, and there `NumPad1` is another one than `1`. egui takes both
//! for the same, says nothing at all of some, and with NumLock off it still knows the place of a digit where the game hears an arrow. So the
//! window's messages are looked at on their way (`hear`), and what egui is told of these keys is put right before it sees it (`put_right`).

use crate::egui::{Event, Key, RawInput};
use crate::engine_keys::PAD;
use std::ffi::c_void;
use std::sync::Mutex;
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};

/// The 5 of the pad with NumLock off (VK_CLEAR). None of the client's commands has it.
const CLEAR: u16 = 0x0c;
const DIGITS: [Key; 10] = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

/// Windows' numbers of the pad's keys that went down (or up) since the last picture.
static HEARD: Mutex<Vec<(u16, bool)>> = Mutex::new(Vec::new());

/// Every message of the client's windows before winit has it. It goes on to winit whatever it is.
pub fn hear(message: *const c_void) -> bool {
    // SAFETY: winit hands over the MSG it has just taken from the queue.
    let Some(message) = (unsafe { message.cast::<MSG>().as_ref() }) else { return false };
    let down = match message.message {
        WM_KEYDOWN | WM_SYSKEYDOWN => true,
        WM_KEYUP | WM_SYSKEYUP => false,
        _ => return false,
    };
    let key = message.wParam.0 as u16;
    if key == CLEAR || PAD.iter().any(|pad| pad.0 == key) {
        let mut heard = HEARD.lock().unwrap_or_else(|error| error.into_inner());
        if heard.len() < 64 {
            heard.push((key, down));
        }
    }
    false
}

/// What egui is told of this key: by its place, else by what stands on it.
fn egui_says(key: u16, event: &Event) -> bool {
    let Event::Key { key: name, physical_key: place, .. } = event else { return false };
    match key {
        0x60..=0x69 => place.unwrap_or(*name) == DIGITS[usize::from(key - 0x60)],
        CLEAR => place.unwrap_or(*name) == Key::Num5,
        0x6b => *name == Key::Plus,
        0x6d => place.unwrap_or(*name) == Key::Minus,
        0x6e => place.is_none() && matches!(name, Key::Period | Key::Comma),
        0x6f => place.unwrap_or(*name) == Key::Slash,
        _ => false,
    }
}

pub fn put_right(raw: &mut RawInput) {
    // else another window of the client has the keyboard, and it is asked too
    if raw.focused {
        give_their_names(raw);
    }
    for event in &mut raw.events {
        // without NumLock it is the key that is written below the digit
        if let Event::Key { key, physical_key: place, .. } = event {
            if place.is_some_and(|place| DIGITS.contains(&place)) && is_a_way(*key) {
                *place = None;
            }
        }
    }
}
fn give_their_names(raw: &mut RawInput) {
    let heard = std::mem::take(&mut *HEARD.lock().unwrap_or_else(|error| error.into_inner()));
    let mut from = 0;
    for (number, down) in heard {
        let at = raw.events.iter().skip(from).position(|event| matches!(event, Event::Key { pressed, .. } if *pressed == down) && egui_says(number, event)).map(|k| from + k);
        let own = PAD.iter().find(|pad| pad.0 == number).map(|pad| Event::Key { key: pad.1, physical_key: None, pressed: down, repeat: false, modifiers: raw.modifiers });
        from = match (at, own) {
            (Some(k), Some(own)) => {
                raw.events[k] = own;
                k + 1
            }
            (Some(k), None) => {
                raw.events.remove(k);
                k
            }
            (None, Some(own)) => {
                raw.events.insert(from, own);
                from + 1
            }
            (None, None) => from,
        };
    }
}
fn is_a_way(key: Key) -> bool {
    use Key::*;
    matches!(key, Insert | Delete | Home | End | PageUp | PageDown | ArrowUp | ArrowDown | ArrowLeft | ArrowRight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::WPARAM;
    fn key(key: Key, place: Option<Key>, pressed: bool) -> Event {
        Event::Key { key, physical_key: place, pressed, repeat: false, modifiers: Default::default() }
    }
    fn names(raw: &RawInput) -> Vec<(Key, Option<Key>, bool)> {
        raw.events.iter().filter_map(|event| match event { Event::Key { key, physical_key, pressed, .. } => Some((*key, *physical_key, *pressed)), _ => None }).collect()
    }
    #[test]
    fn the_pad_is_no_row_of_digits() {
        let send = |all: &[(u32, usize)]| for (message, key) in all {
            let message = MSG { message: *message, wParam: WPARAM(*key), ..Default::default() };
            assert!(!hear((&raw const message).cast()));
        };
        let mut raw = RawInput { focused: true, ..Default::default() };
        // 2 of the row, 1 and * of the pad down, then 1 up; and the pad's 7 without NumLock
        send(&[(WM_KEYDOWN, 0x32), (WM_KEYDOWN, 0x61), (WM_SYSKEYDOWN, 0x6a), (WM_KEYUP, 0x61), (WM_KEYDOWN, 0x24)]);
        raw.events = vec![key(Key::Num2, Some(Key::Num2), true), key(Key::Num1, Some(Key::Num1), true), key(Key::Num1, Some(Key::Num1), false), key(Key::Home, Some(Key::Num7), true)];
        put_right(&mut raw);
        assert_eq!(names(&raw), [(Key::Num2, Some(Key::Num2), true), (PAD[1].1, None, true), (PAD[10].1, None, true), (PAD[1].1, None, false), (Key::Home, None, true)]);
        // the message says it is the digit, whatever winit makes of it
        send(&[(WM_KEYDOWN, 0x61)]);
        raw.events = vec![key(Key::End, Some(Key::Num1), true)];
        put_right(&mut raw);
        assert_eq!(names(&raw), [(PAD[1].1, None, true)]);
        // nothing is left for the next picture
        raw.events = vec![key(Key::Num1, Some(Key::Num1), true)];
        put_right(&mut raw);
        assert_eq!(names(&raw), [(Key::Num1, Some(Key::Num1), true)]);
        // the pad's 5 without NumLock is nobody's
        send(&[(WM_KEYDOWN, 0x0c)]);
        raw.events = vec![key(Key::Num5, Some(Key::Num5), true)];
        put_right(&mut raw);
        assert!(raw.events.is_empty());
    }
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
