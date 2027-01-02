//! The game's own cursors over the engine's picture. Which one, the interface's own code says (play/aim.rs, `cursor`), its pictures are the installed
//! game's, and it becomes the system's cursor as there (0xcabd40, 0xc93a10): 32 pixels times the option "cursorscale", between the picture of 16 or 64
//! pixels and that of 32, each drawn to that size through the four points around (0xcab480).

use crate::egui::{self, ColorImage};
use crate::NativeApp;
use hots_play::play::aim::Cursor;
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS};
use windows::Win32::UI::WindowsAndMessaging::{CallWindowProcW, CreateIconIndirect, EnumThreadWindows, GetCursor, GetWindow, IsWindowVisible, SetCursor, SetWindowLongPtrW, GWLP_WNDPROC, GW_OWNER, HCURSOR, HTCLIENT, ICONINFO, WM_SETCURSOR};

/// 0: the client has its own.
static SHOWN: AtomicIsize = AtomicIsize::new(0);
/// The window's own answer to its messages.
static BEFORE: AtomicIsize = AtomicIsize::new(0);
/// The size, by the game's option; the pictures that are here; the cursors that are made.
#[derive(Default)]
struct Kept {
    scale: Option<f32>,
    pictures: HashMap<String, ColorImage>,
    made: HashMap<String, isize>,
    told: String,
}
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

type Texel = [u8; 4];
/// 0xcab480: the four points on each side in the order of a cubic (1.5, 2.5, 0.5); beside the picture there is nothing.
fn sample(texels: &[Texel], sides: [usize; 2], u: f32, v: f32) -> Texel {
    let (x, y) = (u * sides[0] as f32, v * sides[1] as f32);
    let (left, top) = (x.floor(), y.floor());
    let between = |p: [f32; 4], t: f32| {
        ((1.5 * p[1] - 0.5 * p[0] - 1.5 * p[2] + 0.5 * p[3]) * t + (p[0] - 2.5 * p[1] + 2.0 * p[2] - 0.5 * p[3])) * t * t + 0.5 * (p[2] - p[0]) * t + p[1]
    };
    let at = |across: i32, down: i32, k: usize| {
        let (x, y) = (left as i32 + across, top as i32 + down);
        let inside = (0..sides[0] as i32).contains(&x) && (0..sides[1] as i32).contains(&y);
        if inside { f32::from(texels[y as usize * sides[0] + x as usize][k]) } else { 0.0 }
    };
    std::array::from_fn(|k| {
        let rows = [-1, 0, 1, 2].map(|down| between([-1, 0, 1, 2].map(|across| at(across, down, k)), x - left));
        between(rows, y - top).clamp(0.0, 255.0) as u8
    })
}
/// `side` pixels each way out of the pictures of 16, 32 and 64.
fn drawn(pictures: [Option<&ColorImage>; 3], side: usize) -> Vec<Texel> {
    let [small, middle, large] = pictures.map(|picture| picture.map(|picture| (picture.size, picture.pixels.iter().map(|color| color.to_srgba_unmultiplied()).collect::<Vec<Texel>>())));
    let is_large = side > 32;
    let (lower, upper) = if is_large { (middle, large) } else { (small, middle) };
    let part = if is_large { (side as f32 - 32.0) / 32.0 } else { (side as f32 - 16.0) / 16.0 }.clamp(0.0, 1.0);
    let step = 1.0 / side as f32;
    (0..side * side).map(|n| {
        let (u, v) = ((n % side) as f32 * step, (n / side) as f32 * step);
        let of = |picture: &Option<([usize; 2], Vec<Texel>)>| picture.as_ref().map(|(sides, texels)| sample(texels, *sides, u, v));
        match (of(&lower), of(&upper)) {
            (Some(a), Some(b)) => std::array::from_fn(|k| (f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * part) as u8),
            (a, b) => a.or(b).unwrap_or_default(),
        }
    }).collect()
}
fn made(texels: &[Texel], side: usize, hot: [u32; 2]) -> Option<isize> {
    let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side as i32, biHeight: -(side as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    // SAFETY: the section holds side * side texels of four bytes; the icon keeps a copy of it.
    unsafe {
        let bitmap = CreateDIBSection(None, &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        for (n, [r, g, b, a]) in texels.iter().enumerate() {
            bits.cast::<Texel>().add(n).write([*b, *g, *r, *a]);
        }
        let icon = CreateIconIndirect(&ICONINFO { fIcon: false.into(), xHotspot: hot[0], yHotspot: hot[1], hbmMask: bitmap, hbmColor: bitmap }).ok();
        let _ = DeleteObject(bitmap);
        icon.map(|icon| icon.0 as isize)
    }
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}
/// The client's window: of this thread's the one that is on the screen and belongs to no other.
unsafe extern "system" fn first_shown(window: HWND, found: LPARAM) -> BOOL {
    let is_it = IsWindowVisible(window).as_bool() && GetWindow(window, GW_OWNER).map_or(true, |owner| owner.is_invalid());
    if is_it {
        *(found.0 as *mut HWND) = window;
    }
    BOOL::from(!is_it)
}
/// The system asks the window for the cursor whenever the mouse moves over it.
unsafe extern "system" fn asked(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    let shown = SHOWN.load(Relaxed);
    if message == WM_SETCURSOR && long.0 as u32 & 0xffff == HTCLIENT && shown != 0 {
        SetCursor(HCURSOR(shown as *mut _));
        return LRESULT(1);
    }
    CallWindowProcW(std::mem::transmute::<isize, windows::Win32::UI::WindowsAndMessaging::WNDPROC>(BEFORE.load(Relaxed)), window, message, wide, long)
}
/// The client's own cursor again.
pub fn none() {
    SHOWN.store(0, Relaxed);
}
/// The client's picture it was shown in last.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Before every picture of the client: with the engine's picture gone the cursor goes too.
pub fn go_on(context: &egui::Context) {
    if LAST.load(Relaxed) + 2 < context.cumulative_pass_nr() {
        none();
    }
}
/// In the place of the system's one, from now on. False: its pictures are not here yet.
pub fn show(context: &egui::Context, app: &mut NativeApp, cursor: &Cursor) -> bool {
    let mut kept = KEPT.lock().unwrap_or_else(|error| error.into_inner());
    let kept = kept.get_or_insert_with(Kept::default);
    let scale = *kept.scale.get_or_insert_with(|| super::setting_of_the_account("cursorscale").and_then(|value| value.parse().ok()).unwrap_or(1.0f32).clamp(0.25, 8.0));
    if !kept.made.contains_key(&cursor.name) {
        let mut all = true;
        for path in cursor.pictures.iter().filter(|path| !path.is_empty()) {
            if !kept.pictures.contains_key(path) {
                match app.runtime_ui_assets.pixels(context, path) {
                    Some(picture) => drop(kept.pictures.insert(path.clone(), picture)),
                    None => all = false,
                }
            }
        }
        if !all {
            return false;
        }
        let side = (32.0 * scale) as usize;
        let texels = drawn([0, 1, 2].map(|k: usize| kept.pictures.get(&cursor.pictures[k])), side);
        let icon = made(&texels, side, cursor.hot.map(|x| (x.clamp(0.0, 31.0) * scale) as u32)).unwrap_or(0);
        if let Some(folder) = std::env::var_os("TANK_FIELD_CURSORS") {
            // for the trials: the system's cursor is on no picture of the window
            let bytes: Vec<u8> = texels.iter().flatten().copied().collect();
            let _ = image::save_buffer(std::path::Path::new(&folder).join(format!("{}.png", cursor.name)), &bytes, side as u32, side as u32, image::ColorType::Rgba8);
        }
        kept.made.insert(cursor.name.clone(), icon);
    }
    let icon = kept.made[&cursor.name];
    if icon == 0 {
        return false;
    }
    if BEFORE.load(Relaxed) == 0 {
        // SAFETY: the window belongs to this thread, and its own answer is asked for everything but the cursor.
        unsafe {
            let mut window = HWND::default();
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(first_shown), LPARAM(&mut window as *mut HWND as isize));
            if window.is_invalid() {
                return false;
            }
            BEFORE.store(windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(window, GWLP_WNDPROC), Relaxed);
            SetWindowLongPtrW(window, GWLP_WNDPROC, asked as usize as isize);
        }
    }
    SHOWN.store(icon, Relaxed);
    LAST.store(context.cumulative_pass_nr(), Relaxed);
    // SAFETY: made above and never destroyed.
    unsafe { SetCursor(HCURSOR(icon as *mut _)) };
    if kept.told != cursor.name {
        kept.told.clone_from(&cursor.name);
        crate::write_runtime_log(&format!("[ENGINE] cursor {}, taken by the system: {}", cursor.name, unsafe { GetCursor() }.0 as isize == icon));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_cursor_of_its_own_size_stays_as_it_is() {
        let picture = |side: usize, of: u8| ColorImage::new([side; 2], (0..side * side).map(|n| egui::Color32::from_rgba_unmultiplied((n % side) as u8, (n / side) as u8, of, 255)).collect());
        let (small, middle, large) = (picture(16, 10), picture(32, 20), picture(64, 40));
        let all = [Some(&small), Some(&middle), Some(&large)];
        assert_eq!(drawn(all, 32), middle.pixels.iter().map(|color| color.to_srgba_unmultiplied()).collect::<Vec<_>>());
        assert_eq!(drawn(all, 64), large.pixels.iter().map(|color| color.to_srgba_unmultiplied()).collect::<Vec<_>>());
        // half way between the two
        assert_eq!(drawn(all, 48)[48 * 24 + 24], [24, 24, 30, 255]);
        assert_eq!(drawn([None, Some(&middle), None], 58).len(), 58 * 58);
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
