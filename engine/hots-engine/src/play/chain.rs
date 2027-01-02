//! The swap chain the client gets when nobody needs a window of the system: an object of ours in the place of IDXGISwapChain. The
//! picture is drawn into a plain texture; another size is another texture. Used by 0xc8e220, 0xc8e040, 0xca5350 and 0xc93cd0 only, in
//! their windowed way: the methods below are all they call there, any other stops the player.
use super::super::{stop, system::{self, machine, Machine}};
use crate::rt::*;

static mut CHAIN: u64 = 0;
static mut DEVICE: u64 = 0;
static mut TEXTURE: u64 = 0;
/// How often the client holds the chain, and what it asked for: DXGI_SWAP_CHAIN_DESC.
static mut HELD: u32 = 0;
static mut WISH: [u32; 18] = [0; 18];
const METHODS: u64 = 18; // of IDXGISwapChain

/// Inside another program always; elsewhere at one's wish, to compare with the system's.
pub unsafe fn wanted() -> bool { (*std::ptr::addr_of!(super::super::live::SURFACE)).is_some() || std::env::var_os("PLAY_OWN_CHAIN").is_some() }
pub unsafe fn is_ours() -> bool { CHAIN != 0 }

/// `wish` is the description the client made for the system.
pub unsafe fn make(m: &mut Machine, device: u64, wish: u64, size: (u32, u32)) -> u64 {
    let table = m.crt.take(8 * METHODS, 16);
    for k in 0..METHODS {
        let at = system::OWN + 0x2000 + 16 * k;
        w64(table + 8 * k, at);
        m.names.insert(at, if k == 8 { "own!Present".into() } else { format!("own!chain method {k}") });
    }
    CHAIN = m.crt.take(64, 16);
    w64(CHAIN, table);
    DEVICE = device;
    WISH = rd(wish);
    for (k, n) in [(0, size.0), (1, size.1)] { if WISH[k] == 0 { WISH[k] = n } } // 0: as large as the window
    HELD = 1;
    texture();
    CHAIN
}
/// The buffer, held once more for who asks.
pub unsafe fn buffer() -> u64 {
    super::method(TEXTURE, 1, &[]); TEXTURE }

unsafe fn texture() {
    // DXGI_USAGE_SHADER_INPUT, RENDER_TARGET_OUTPUT, UNORDERED_ACCESS as D3D11_BIND_FLAG
    let bind = [(0x10, 8), (0x20, 0x20), (0x400, 0x80)].iter().filter(|b| WISH[9] & b.0 != 0).map(|b| b.1).sum::<u32>();
    let d: [u32; 11] = [WISH[0], WISH[1], 1, 1, WISH[4], WISH[7], WISH[8], 0, bind, 0, 0]; // D3D11_TEXTURE2D_DESC
    let mut made = 0u64;
    let r = super::method(DEVICE, 5, &[d.as_ptr() as u64, 0, &mut made as *mut u64 as u64]) as u32;
    if r != 0 { stop(&format!("no texture of {}x{} for the picture: {r:x}", d[0], d[1])) }
    if TEXTURE != 0 {
        let held = super::method(TEXTURE, 2, &[]) as u32;
        if held != 0 { println!("the picture's former texture is still held {held} times") }
    }
    TEXTURE = made;
}

pub unsafe fn answer(m: &mut Machine, a: &[u64; 16]) -> u64 {
    match (m.target - system::OWN - 0x2000) / 16 {
        0 => { // QueryInterface: IUnknown, IDXGIObject, IDXGIDeviceSubObject, IDXGISwapChain
            const KNOWN: [u32; 4] = [0, 0xaec2_2fb8, 0x3d3e_0379, 0x310d_36a0];
            if !KNOWN.contains(&r32(a[1])) { w64(a[2], 0); return 0x8000_4002 }
            HELD += 1;
            w64(a[2], CHAIN);
            0
        }
        1 => { HELD += 1; HELD as u64 }
        2 => { HELD = HELD.saturating_sub(1); HELD as u64 }
        9 => { // GetBuffer
            if a[1] as u32 != 0 { return 0x887a_0001 }
            w64(a[3], buffer());
            0
        }
        10 => if a[1] as u32 == 0 { 0 } else { 0x887a_0022 }, // SetFullscreenState: a picture without a window has none
        11 => { if a[1] != 0 { w32(a[1], 0) } if a[2] != 0 { w64(a[2], 0) } 0 }
        12 => { for (k, w) in (*std::ptr::addr_of!(WISH)).iter().enumerate() { w32(a[1] + 4 * k as u64, *w) } 0 }
        13 => { // ResizeBuffers(count, width, height, format, flags); 0: as large as the window, the former count and format
            for (k, n) in [(10, a[1]), (4, a[4])] { if n as u32 != 0 { WISH[k] = n as u32 } }
            let window = super::SIZE;
            for (k, n, own) in [(0, a[2], window.0), (1, a[3], window.1)] { WISH[k] = if n as u32 != 0 { n as u32 } else { own } }
            WISH[16] = a[5] as u32;
            texture();
            0
        }
        // GetContainingOutput, for the gamma of the monitor (0xc93cd0), which in a window has none either: DXGI_ERROR_NOT_CURRENTLY_AVAILABLE
        15 => { w64(a[1], 0); 0x887a_0022 }
        k => stop(&format!("the client asks our swap chain for method {k}")),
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
