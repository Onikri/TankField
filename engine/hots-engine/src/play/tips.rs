//! The interface's own hints and the presses into the table of the key Tab, by the place of the client's pointer on the picture. The game's
//! ways of the mouse are not used: which frame lies there is found here, by the places of the frames that are shown.
//!
//! A frame has its tooltip frame (0x143d910, the layout's <TooltipFrame>) or a text (0x143d6c0, <Tooltip>), which goes into the common one
//! (0x1428200); 0x14585e0 shows it so when +0x4b has the bit 2 (<AcceptsMouseTooltip>), by 0x14995e0(tooltip, frame): the tooltip lays itself
//! out beside the frame. The rows of talents put the talent and the player into it when they hear of the pointer over a cell, the second of a
//! frame's messages (0x8d9e30, 0x8d9680). 0x14989f0(tooltip) takes it away.
//!
//! Every kind of frame has a method for the pointer that comes over it and one for the pointer that leaves (0x144d000 and 0x144d070 of the plain
//! frame send the messages 2 and 3). The kinds do there what is theirs: a control is marked and sounds (0x1460a50, 0x1485f30), the portrait of a
//! group writes the words of its tooltip (0x8abd90).
use super::{call, screen};
use crate::rt::{Target as Place, *};

const TOOLTIP_OF: u32 = 0x143d910;
const TEXT_OF: u32 = 0x143d6c0;
const COMMON: u32 = 0x1428200;
const SHOW: u32 = 0x14995e0; // tooltip, frame
const HIDE: u32 = 0x14989f0; // tooltip
const HAS_LISTENERS: u32 = 0x142c250; // frame + 0xb8, which message
const LISTENERS: u32 = 0x142c0f0;
const TELL: u32 = 0x2de740; // listeners, message
const MESSAGE: u64 = 0x2642220;
const POINTER_OVER: u64 = 2;
const COMES: u64 = 61; // the places of the two methods in a frame's table
const LEAVES: u64 = 62;
const TABLE: &str = "GameUI/UIContainer/FullscreenUpperContainer/HeroLeaderPanel";
const CHOOSE_A_TAB: u32 = 0x153c1e0; // the TabControl, which
const FILL_THE_TABLE: u32 = 0x8b94b0; // the table, 0
const MARK_THE_ORDER: u32 = 0x8b9a60; // the table
const TALENTS: u64 = 0; // 0x8b73d0 names the tabs in this order: talents, statistics, deaths

/// Where the client's pointer is, in the picture's pixels, when it is over the picture and over nothing of the client's own.
pub static mut POINTER: Option<[f32; 2]> = None;
/// The interface, the pointer and the number of the picture it was last looked for in; the tooltip that is shown and its frame.
static mut LAST: (u64, Option<[f32; 2]>, u32) = (0, None, 0);
static mut SHOWN: (u64, u64) = (0, 0);

unsafe fn is_in(at: [f32; 2], [left, top, right, bottom]: [f32; 4]) -> bool { at[0] >= left && at[0] < right && at[1] >= top && at[1] < bottom }
/// The frame that has a tooltip at this place: the last one drawn.
unsafe fn frame_at(at: [f32; 2]) -> Option<(u64, u64)> {
    let table = table().filter(|t| is_in(at, table_place(*t)));
    let (mut found, mut next) = (None, vec![table.unwrap_or_else(|| screen::root())]);
    while let Some(frame) = next.pop() {
        if r8(frame + 0x48) & 1 == 0 { continue }
        if r8(frame + 0x4b) & 2 != 0 && is_in(at, screen::place(frame)) {
            let own = call(Place::Rva(TOOLTIP_OF), &[frame]);
            let tooltip = if own != 0 { own } else if r32(call(Place::Rva(TEXT_OF), &[frame])) >= 4 { call(Place::Rva(COMMON), &[]) } else { 0 };
            if tooltip != 0 { found = Some((tooltip, frame)) }
        }
        next.extend(screen::children(frame).into_iter().rev());
    }
    found
}
/// One of the frame's own methods that take nothing but the frame.
unsafe fn method(frame: u64, which: u64) { call(Place::Address(r64(r64(frame) + 8 * which)), &[frame]); }
/// The frame the pointer was over may have been taken down since.
unsafe fn is_there(frame: u64) -> bool {
    let mut next = vec![screen::root()];
    while let Some(one) = next.pop() {
        if one == frame { return true }
        next.extend(screen::children(one));
    }
    false
}
/// PLAY_POINT=LOOP:X:Y,...: the pointer goes there at that loop; `LOOP:X:Y!` is a press. For trials without the client.
unsafe fn trial() {
    static mut WAY: Option<Vec<(u32, [f32; 2], bool)>> = None;
    let way = (*std::ptr::addr_of_mut!(WAY)).get_or_insert_with(|| std::env::var("PLAY_POINT").unwrap_or_default().split(',').filter_map(|p| {
        let mut parts = p.trim_end_matches('!').split(':');
        Some((parts.next()?.parse().ok()?, [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?], p.ends_with('!')))
    }).collect());
    while way.first().is_some_and(|p| super::LOOP >= p.0) {
        let (at, place, pressed) = way.remove(0);
        POINTER = Some(place);
        if pressed { println!("PRESS {at}: {:?}", press(place)) }
    }
}
pub unsafe fn before_a_picture() {
    trial();
    let interface = r64(img(screen::INTERFACE));
    if interface == 0 { return }
    if LAST.0 != interface { (LAST, SHOWN) = ((interface, None, 0), (0, 0)) }
    // things come and go under a pointer that rests
    LAST.2 = LAST.2.wrapping_add(1);
    if LAST.1 == POINTER && (POINTER.is_none() || LAST.2 % 8 != 0) { return }
    LAST.1 = POINTER;
    let now = POINTER.and_then(|at| frame_at(at)).unwrap_or((0, 0));
    if now == SHOWN && (now.0 == 0 || screen::seen(now.0)) { return }
    let comes = now.1 != SHOWN.1;
    if comes && SHOWN.1 != 0 && is_there(SHOWN.1) { method(SHOWN.1, LEAVES) }
    if SHOWN.0 != 0 && SHOWN.0 != now.0 { call(Place::Rva(HIDE), &[SHOWN.0]); }
    SHOWN = now;
    let (tooltip, frame) = now;
    if tooltip == 0 { return }
    if comes {
        method(frame, COMES);
    } else if call(Place::Rva(HAS_LISTENERS), &[frame + 0xb8, POINTER_OVER]) as u8 != 0 { // its tooltip went away under a pointer that rests
        let message = [img(MESSAGE), 0, POINTER_OVER, frame, 0, 0];
        call(Place::Rva(TELL), &[call(Place::Rva(LISTENERS), &[frame + 0xb8, POINTER_OVER]), message.as_ptr() as u64]);
    }
    call(Place::Rva(SHOW), &[tooltip, frame]);
    if std::env::var_os("PLAY_POINT").is_some() { println!("HINT {}: {} by {}", super::LOOP, screen::name(tooltip), screen::name(frame)) }
}
/// For the automation and the log: the name of the frame whose tooltip is shown.
pub unsafe fn over() -> String { if SHOWN.1 == 0 { String::new() } else { screen::name(SHOWN.1) } }

/// The table that is open. In a replay the panel itself is seen all the time and what is shut is the container in it.
unsafe fn table() -> Option<u64> { screen::frames(TABLE).into_iter().find(|f| screen::seen(*f) && screen::frames_from(*f, "HeroLeaderPanelContainer").into_iter().any(|inner| screen::seen(inner))) }
unsafe fn table_place(table: u64) -> [f32; 4] { screen::frames_from(table, "HeroLeaderPanelContainer").first().map_or([0.0; 4], |f| screen::place(*f)) }
/// The open table as it lies on the picture: the world does not hear of the presses into it.
pub unsafe fn place_of_the_table() -> Option<[f32; 4]> { if r64(img(screen::INTERFACE)) == 0 { None } else { table().map(|t| table_place(t)) } }
/// A press into the table: a tab, the order of the statistics (0x8b87e0: by this column, or no longer by it), the cross. What it hit.
pub unsafe fn press(at: [f32; 2]) -> &'static str {
    let Some(table) = table() else { return "" };
    let part = |path: &str| screen::frames_from(table, &format!("HeroLeaderPanelContainer/{path}"));
    let hit = |frame: u64| screen::seen(frame) && r8(frame + 0x48) & 0x42 == 0x42 && is_in(at, screen::place(frame)); // enabled, 0x143f9c0
    if part("CloseButton").into_iter().any(|f| hit(f)) {
        screen::key(9, true);
        screen::key(9, false);
        return "close";
    }
    for (k, name) in ["ShowTalentsButton", "ShowStatsButton", "ShowDeathRecapButton"].into_iter().enumerate() {
        if part(&format!("TabControl/{name}")).into_iter().any(|f| hit(f)) {
            call(Place::Rva(CHOOSE_A_TAB), &[r64(table + 0x130), TALENTS + k as u64]);
            return name;
        }
    }
    let order = if part("TabControl/ClearSortButton").into_iter().any(|f| hit(f)) { Some(0) } else {
        (0..r32(table + 0x1b8) as u64).map(|k| r64(r64(table + 0x1c8) + 8 * k)).find(|f| *f != 0 && hit(*f)).map(|f| if r64(table + 0x1d0) == f { 0 } else { f })
    };
    let Some(order) = order else { return "" };
    w64(table + 0x1d0, order);
    call(Place::Rva(FILL_THE_TABLE), &[table, 0]);
    call(Place::Rva(MARK_THE_ORDER), &[table]);
    "order"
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
