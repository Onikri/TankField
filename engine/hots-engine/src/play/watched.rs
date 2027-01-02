//! The player the interface looks at: his hero's portrait, bars and buttons at the place the game has them. Nothing of the match is touched:
//! it is what a viewer of a replay does with the keys UI/Hotkey/ObservePlayer0.. (0x8c7dc0), without the camera that goes with it (0x753110).
//!
//! 0x6a5880(player, user) says who is looked at (0x10: nobody); 0x794e70, 0x657ee0 ask for it. The frames of the script's dialogs take
//! what they show for that player when it changes for him, and all of it when they are told whom to look at (0x795b50, the script's
//! DialogControlSetObservedType): 0x795000(control + 0x70, control, 0). So they are told here, all that look at a player (+0x90 is not 0).
//! The panels UISetFrameVisible turns on and off hear of every change of the player's switches (0x2038650): they get the switches as they
//! are for him (0xa07030, one of 0x25). The buttons are those of what the interface has as selected (0x34ce4d0).
use super::{call, live, screen, tactics};
use crate::rt::{Target as Place, *};

const NOBODY: u8 = 0x10;
const CONSOLE: &str = "GameUI/UIContainer/ConsoleUIContainer";
const WHAT_IS_SEEN: u32 = 0x6a4870; // the players whose sight the picture has (+0x14): that of who is looked at, or everybody's
const LOOK_AT: u32 = 0x6a5880; // player, user
const SHOWN_CLEAR: u32 = 0x75f490; // &flags, player: the interface's own selection
const SHOWN_SET: u32 = 0x75f850; // &tags, how many, &flags, player: these and no others (0x75f370 takes them out)
const SHOWN: u64 = 0x34ce4d0;
const TAGS_OF: u32 = 0x202ec20; // selection, tags, how many at most
const DRAW_ANEW: u32 = 0x795000; // control + 0x70, control, 0
const TELL: u32 = 0x2de740; // listeners, message
const SWITCH: u32 = 0xa07030; // player, which: whether it is on
const PLAYER_OF_A_TEAM: u32 = 0x780320; // team, place
const SWITCH_LISTENERS: u64 = 0x35d0560 + 0x10;
const SWITCH_MESSAGE: u64 = 0x29b4b28;

/// Whom the client wants to look at, 0: nobody; before every picture it is seen to that it is so (a match taken back has what was then).
pub static mut WANTED: u8 = 0;
/// The hero whose buttons were shown last, or what the player has selected when he is led from here.
static mut HERO: Vec<u32> = Vec::new();

/// The place of who is looked at: +0xe the player, +0xf the user.
pub(super) unsafe fn eyes() -> u64 { !(r32(img(0x339feb8)).wrapping_sub(r32(img(0x32c51f8)))) as u64 | (!(r32(img(0x339febc)).wrapping_sub(r32(img(0x32c403c)))) as u64) << 32 }
/// The picture keeps the sight of both teams, as the client had it before: for what is seen nobody is looked at.
/// Who plays sees what his team sees, as in the game, unless `BOTH_SIGHTS`: then the picture is asked for as a viewer's.
pub unsafe fn with_everybodys_eyes(work: impl FnOnce()) {
    let eyes = eyes();
    if WANTED == 0 || !is_viewer() && !BOTH_SIGHTS { return work() }
    let was = (r32(eyes), r8(eyes + 0xe));
    let key = r32(img(KEY_OF_THE_BITS));
    if !is_viewer() { w32(eyes, (was.0 ^ key | A_VIEWER) ^ key) }
    w8(eyes + 0xe, NOBODY);
    work();
    w8(eyes + 0xe, was.1);
    w32(eyes, was.0);
}
/// The led player's picture has the sight of both teams.
pub static mut BOTH_SIGHTS: bool = false;
const KEY_OF_THE_BITS: u64 = 0x32c3850;
/// Bits of the place of who is looked at, +0 (docs/handover/player-role.md): 0x269ea0 asks for these two, a viewer of either kind.
const A_VIEWER: u32 = 0x30;
unsafe fn is_viewer() -> bool { (r32(eyes()) ^ r32(img(KEY_OF_THE_BITS))) & A_VIEWER != 0 }
const TAKE_THE_ROLE: u32 = 0x6a7830; // user, player, kind 0: who sits here is this player and no viewer
const ROLE_IS_TAKEN: u32 = 0x6a7610; // user: selection, panels and the rest go over to him; the game calls it after the other one (0xd012b0)
const ROLE_HAS_CHANGED: u32 = 0x75b7d0; // &those who listen: each hears what is not as it was when he heard last
const WHO_HEARS_OF_THE_ROLE: u64 = 0x339fec0;
/// The place as it was for the viewer: he gets it back when nobody is led.
static mut THE_VIEWERS: [u8; 0x3c] = [0; 0x3c];
/// The one who leads a hero is that player for the engine, as in Try Mode: its own panels, aim, sounds and sight. A match that is only
/// watched has a viewer (0x6a59e0). Asked before every picture, for a match taken back has the role it had then. True: it has changed.
unsafe fn role(player: u8) -> bool {
    let at = eyes();
    let plays = player != NOBODY && !live::is_heard(player);
    if plays {
        if !is_viewer() && r8(at + 0xc) == player { return false }
        // the heroes without a person behind them are led by the one at this computer
        let Some(user) = tactics::who_speaks_for(player) else { return false };
        if is_viewer() { THE_VIEWERS = rd(at) }
        call(Place::Rva(TAKE_THE_ROLE), &[user as u64, player as u64, 0]);
        call(Place::Rva(ROLE_IS_TAKEN), &[user as u64]);
    } else {
        if is_viewer() { return false }
        std::ptr::copy_nonoverlapping(std::ptr::addr_of!(THE_VIEWERS) as *const u8, at as *mut u8, 0x3c);
        // as TAKE_THE_ROLE ends: the interface hears of it, else the viewer's panel at the top stays away, and who takes the role again is nobody new
        call(Place::Rva(WHAT_IS_SEEN), &[]);
        call(Place::Rva(ROLE_HAS_CHANGED), &[img(WHO_HEARS_OF_THE_ROLE)]);
    }
    true
}
const LOOK_OF_A_MODEL: u32 = 0x1ad4c70; // actor, &which, choices: the data's Aspects by who looks on (Person) and what the owner is to him (RegardsAs)
/// What the owner of a sound is to who looks on: 0 himself, 1 an ally, 2 neutral, 3 an enemy; to nobody everyone is neutral. By it a sound has its
/// category and its loudness (LocalVolumeAdjustment and the like).
const OWNER_OF_A_SOUND: u32 = 0x68c880;
/// (actor of a sound, &where, &how loud): whether who looks on hears it.
const HEARD_OR_NOT: u32 = 0x1c325c0;
/// (players an actor is there for): whether all of those whose sight the picture has (+0x14) are among them. By the actor's VisibleTo and Filter: many sounds are for the player alone,
/// others for all but him.
const IS_FOR_THEM: u32 = 0x1c11ff0;
/// (&what the match's stage is made with): +0x18 the players the stage keeps a sight of its own for: the fog as each of them has it, and with every
/// model whether each of them sees it (0x1b21360). They are those who were in the lobby. In a sandbox the other places get their heroes later,
/// and whoever leads one would see nothing at all, not even his own hero: so it is all ten, as in a match of ten.
const STAGE: u32 = 0x7874d0;
const ALL_TEN: u32 = 0x7fe;
static mut WITH_HIS: [Option<&'static Port>; 6] = [None; 6];
/// For the table of ports: which model an actor wears and whose a sound is are asked for the player that is looked at, also while the sight is
/// everybody's. Otherwise what is only his, the mark of his click for one, would be a stranger's and invisible, and his own sounds silent.
pub unsafe fn takes(p: &'static Port) -> Option<&'static Port> {
    let (k, run): (usize, unsafe fn(&[u64]) -> u64) = match p.rva { LOOK_OF_A_MODEL => (0, looks), OWNER_OF_A_SOUND => (1, owner), HEARD_OR_NOT => (2, heard), IS_FOR_THEM => (3, is_for_him), STAGE => (4, stage), WORD_ON_A_FRAME => (5, word), _ => return None };
    WITH_HIS[k] = Some(p);
    Some(Box::leak(Box::new(Port { rva: p.rva, name: p.name, args: p.args, result: p.result, floats: p.floats, float_result: p.float_result, run })))
}
unsafe fn stage(args: &[u64]) -> u64 {
    let for_whom = args[0] + 0x18;
    w32(for_whom, r32(for_whom) | ALL_TEN);
    (WITH_HIS[4].unwrap().run)(args)
}
unsafe fn looks(args: &[u64]) -> u64 { with_his_eyes(0, args) }
unsafe fn owner(args: &[u64]) -> u64 { with_his_eyes(1, args) }
unsafe fn heard(args: &[u64]) -> u64 { with_his_eyes(2, args) }
/// What is for him alone would not be there while the picture has everybody's sight, and what is for all but him would.
unsafe fn is_for_him(args: &[u64]) -> u64 {
    let sight = eyes() + 0x14;
    let was = r32(sight);
    if (1..=10).contains(&WANTED) { w32(sight, 1 << WANTED) }
    let is = with_his_eyes(3, args);
    w32(sight, was);
    is
}
unsafe fn with_his_eyes(k: usize, args: &[u64]) -> u64 {
    let at = eyes() + 0xe;
    let was = r8(at);
    if (1..=10).contains(&WANTED) { w8(at, WANTED) }
    let which = (WITH_HIS[k].unwrap().run)(args);
    w8(at, was);
    which
}
/// The controls of the script's dialogs: the table 0xab7380 looks them up in.
unsafe fn controls() -> Vec<u64> {
    let (count, buckets, link) = (r32(img(0x2f71798)) as u64, r64(img(0x2f717a8)), r64(img(0x2f717b8)));
    let mut all = Vec::new();
    for k in 0..count {
        let first = r64(buckets + 8 * k);
        let mut at = if first == 0 { 0 } else { r64(first) & !1 };
        while at != 0 && at != u64::MAX {
            all.push(r64(at - link + 0x10));
            if r8(at) & 1 != 0 { break }
            at = r64(at);
        }
    }
    all.retain(|c| *c != 0);
    all
}
const LOOKS_AT: u32 = 0x795b50; // control + 0x70, kind: the script's DialogControlSetObservedType
const VISIBLE: u32 = 0xc; // the property DialogControlSetVisible (0x2096950) sets
/// A property of a control as it is for a player: none when nothing was said of him.
unsafe fn is_for(control: u64, property: u32, player: u8) -> Option<bool> {
    let mut at = r64(control + 0x58);
    while at != 0 && at & 1 == 0 {
        let p = if at & 2 != 0 { at & !3 } else { at - 8 };
        if r32(p + 0x18) == property {
            if r32(p + 0x1c) >> player & 1 == 0 { return None }
            let value = call(Place::Address(r64(r64(p) + 0x20)), &[p, player as u64]);
            return (value != 0).then(|| r32(value) != 0);
        }
        at = r64(p + 0x10);
    }
    None
}
/// A control of the script looks at the viewer himself (kind 0) or at who is looked at (kind 1, what it is when nothing was said); who plays
/// is both (0x794e70). For a viewer the two are not one: the panel of announcements (0) shows his window, and the labels in it (1) are as
/// the layout has them, `[NOTIFICATION TEXT]`. So with somebody looked at all are of the second kind, which is the same as the first as
/// long as there is nobody. Only what the script shows to the viewer alone (both teams above) stays his, with all that is in it.
unsafe fn dialogs_are_his(player: u8) {
    static mut DONE: (u32, u8, usize) = (0, 0, 0);
    let all: Vec<u64> = controls().into_iter().filter(|c| r64(c + 0x78) != 0).collect();
    if std::mem::replace(&mut DONE, (super::LOOP, player, all.len())) == (super::LOOP, player, all.len()) { return }
    let his: Vec<u64> = all.iter().copied().filter(|c| r32(c + 0x90) == 0).collect();
    if his.is_empty() { return }
    let viewers: Vec<u64> = his.iter().filter(|c| is_for(**c, VISIBLE, 0) == Some(true) && is_for(**c, VISIBLE, player) == Some(false)).map(|c| r64(c + 0x78)).collect();
    for control in his {
        let mut frame = r64(control + 0x78);
        while frame != 0 && !viewers.contains(&frame) { frame = r64(frame + 0x50) }
        if frame == 0 { call(Place::Rva(LOOKS_AT), &[control + 0x70, 1]); }
    }
}
/// A word of the script about a control is kept by player, and 0x78e320(control + 0x70, property, at once) puts it on the frame only when the
/// player looked at has one. So for a player the script said nothing of, the frame stays as the word for the one before left it. In the game
/// nobody becomes another in the middle of a match; here a player takes the viewer's place after the script has made its interface, and
/// what it had hidden from the viewer alone (uilib.galaxy, FullscreenOverlaysInitialize and ...Rework: the pictures over the whole screen,
/// Abathur's symbiote, Murky's egg, the inside of Stitches, a flying dragon) stayed hidden from him too. So it is kept what a frame was
/// before the first word about it, and who comes in the place of another gets that where nothing was said of him (`as_never_said`).
const WORD_ON_A_FRAME: u32 = 0x78e320;
const LOOKED_AT_BY: u32 = 0x794e70; // kind of a control (+0x90): the player whose words count for it
static mut BEFORE_A_WORD: std::collections::BTreeMap<u64, (u64, bool)> = std::collections::BTreeMap::new(); // frame: its layout, shown or not
unsafe fn word(args: &[u64]) -> u64 {
    let (frame, property) = (r64(args[0] + 8), args[1]);
    if frame != 0 && r32(property + 0x18) == VISIBLE {
        let player = call(Place::Rva(LOOKED_AT_BY), &[r32(args[0] + 0x20) as u64]) as u8;
        let before = &mut *std::ptr::addr_of_mut!(BEFORE_A_WORD);
        static mut OF: u64 = 0; // another match has another interface, and its frames may lie where the old ones did
        if std::mem::replace(&mut OF, r64(img(screen::INTERFACE))) != r64(img(screen::INTERFACE)) { before.clear() }
        let layout = r64(frame + 8);
        if player < NOBODY && r32(property + 0x1c) >> player & 1 != 0 && before.get(&frame).is_none_or(|b| b.0 != layout) { before.insert(frame, (layout, screen::wanted(frame))); }
    }
    (WITH_HIS[5].unwrap().run)(args)
}
unsafe fn as_never_said() {
    let before = &mut *std::ptr::addr_of_mut!(BEFORE_A_WORD);
    for control in controls() {
        let frame = r64(control + 0x78);
        let Some(&(layout, shown)) = before.get(&frame) else { continue };
        let player = call(Place::Rva(LOOKED_AT_BY), &[r32(control + 0x90) as u64]) as u8;
        if player >= NOBODY || r64(frame + 8) != layout || is_for(control, VISIBLE, player).is_some() { continue }
        before.remove(&frame);
        screen::show(frame, shown);
    }
}
/// A match is taken back by a viewer, as the game itself only does it. The script makes its interface at the first loops for the role there is then:
/// made for a player it would be gone for the rest of the match as soon as nobody is led. The role is taken again where the way ends.
pub unsafe fn before_the_way_back() {
    let wanted = std::mem::replace(&mut WANTED, 0);
    before_a_picture();
    WANTED = wanted;
}
pub unsafe fn before_a_picture() {
    if live::is_under_way() { return } // `before_the_way_back`
    let player = if (1..=10).contains(&WANTED) { WANTED } else { NOBODY };
    if r64(img(screen::INTERFACE)) == 0 || (player == NOBODY && (*std::ptr::addr_of!(HERO)).is_empty()) { return }
    static mut SIGHTS: bool = false;
    let another = role(player);
    let mut other = another | (std::mem::replace(&mut SIGHTS, BOTH_SIGHTS) != BOTH_SIGHTS);
    if player != NOBODY && is_viewer() { dialogs_are_his(player) }
    other |= r8(eyes() + 0xe) != player;
    // Portrait and buttons are for the players a viewer can look at (+8, one bit each; 0x6a49a0), and that is who was there when the match
    // began (0x6a59e0). Who got his hero later is one of them from now on.
    let known = eyes() + 8;
    if player != NOBODY && r32(known) >> player & 1 == 0 {
        w32(known, r32(known) | 1 << player);
        other = true;
    }
    if other {
        // who plays is looked at with his own user, as 0x6a7830 has it, also when the hero has no person of his own behind him
        let user = if player == NOBODY { NOBODY } else if !is_viewer() { r8(eyes() + 0xd) } else { tactics::user_of(player).unwrap_or(NOBODY) };
        call(Place::Rva(LOOK_AT), &[player as u64, user as u64]);
        with_everybodys_eyes(|| { call(Place::Rva(WHAT_IS_SEEN), &[]); });
    }
    let shown = match player {
        NOBODY => Vec::new(),
        _ if live::is_heard(player) => tactics::hero_of(player).into_iter().collect(),
        _ => tactics::led(player).0,
    };
    let mut tags = [0u32; 0x20];
    let none = call(Place::Rva(TAGS_OF), &[img(SHOWN), tags.as_mut_ptr() as u64, 0x20]) as u8 == 0;
    if other || shown != *std::ptr::addr_of!(HERO) || (none && !shown.is_empty()) {
        let flags = 0x17u32; // nobody's click: as the interface sets its selection anew by itself (0x75f2b0), the unit says nothing
        let flags = &flags as *const u32 as u64;
        call(Place::Rva(SHOWN_CLEAR), &[flags, NOBODY as u64]);
        if !shown.is_empty() { call(Place::Rva(SHOWN_SET), &[shown.as_ptr() as u64, shown.len() as u64, flags, NOBODY as u64]); }
    }
    HERO = shown;
    if !other { return }
    // the buttons come by themselves with the first hero, and nothing takes them away again
    if player == NOBODY { for f in screen::frames(&format!("{CONSOLE}/CommandPanel")) { screen::show(f, false) } }
    if another { as_never_said() }
    for control in controls() {
        if r64(control + 0x78) != 0 && r32(control + 0x90) != 0 { call(Place::Rva(DRAW_ANEW), &[control + 0x70, control, 0]); }
    }
    for switch in 0..0x25u32 {
        let mut message = [0u64; 5];
        (message[0], message[2], message[3]) = (img(SWITCH_MESSAGE), 2, player as u64);
        message[4] = switch as u64 | (call(Place::Rva(SWITCH), &[player as u64, switch as u64]) & 1) << 32;
        call(Place::Rva(TELL), &[img(SWITCH_LISTENERS), message.as_ptr() as u64]);
    }
}
/// The hero's panel as it lies on the picture: left, top, right, bottom in pixels. The buttons by their number (gamehotkeys.txt,
/// UI/Hotkey/CommandButton00 and on; 30 to 35 the ones talents give); the portraits of his groups (groups.rs) by the group's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panel { pub portrait: [f32; 4], pub bars: [f32; 4], pub buttons: Vec<(u8, [f32; 4])>, pub groups: Vec<(u8, [f32; 4])>, /// the sign of new talents, where it stands when it is there
    pub new_talents: Option<[f32; 4]> }
pub unsafe fn panel() -> Option<Panel> {
    if WANTED == 0 { return None }
    let place = |path: String| screen::frames(&path).into_iter().find(|f| screen::seen(*f)).map(|f| screen::place(f));
    let portrait = place(format!("{CONSOLE}/HeroConsolePanel/PortraitFrameImage"))?;
    let bars = place(format!("{CONSOLE}/HeroConsolePanel/HeroStatsFrame")).unwrap_or_default();
    let buttons = (0..=15).chain(30..=35).filter_map(|k| place(format!("{CONSOLE}/CommandPanel/CommandButton{k:02}")).map(|p| (k, p))).filter(|(_, p)| p[2] > p[0] && p[3] > p[1]).collect();
    let sign = |part: &str| place(format!("{CONSOLE}/HeroTalentTreeSelectionIndicatorContainer/HeroTalentTreeSelectionIndicator/{part}"));
    let new_talents = sign("TalentAlertLabel").zip(sign("TalentAlertSubLabel")).map(|(a, b)| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let of_a_group = |f: &u64| (screen::seen(*f) && r8(f + 0x218) < 10).then(|| (r8(f + 0x218), screen::place(*f))); // which one: 0x8ab9e0
    let groups = screen::frames(&format!("{CONSOLE}/ControlGroupPanel")).into_iter().filter(|f| screen::seen(*f)).flat_map(|f| screen::below(f, "ControlGroupButton")).filter_map(|f| of_a_group(&f)).collect();
    Some(Panel { portrait, bars, buttons, groups, new_talents })
}
/// A cell of the interface that shows a talent a player has: `index` of the hero's TalentTreeArray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { pub player: u8, pub index: u32, pub place: [f32; 4] }
/// Those below the portraits at the top and those of the table the key Tab opens. A row is a CPlayerHeroSelectedTalentTreeFrame: its player
/// at +0x130, or by the team +0x134 and the place in it +0x138 (0x8d3da0); its cells at +0x150, +0x140 of them (0x8d9790). A cell has the
/// talent's place in the array at +0x154, more than there are as long as none is chosen (0x87d230).
pub unsafe fn cells() -> Vec<Cell> {
    const UPPER: &str = "GameUI/UIContainer/FullscreenUpperContainer";
    const TABLES: [&str; 2] = ["ObserverHeroOverviewPanel/TalentsOverview/TalentOverview/HeroTalentsPanelContainer", "HeroLeaderPanel/HeroLeaderPanelContainer/TabControl"];
    const ROW: &str = "TalentsContainerFrame/SelectionUnitStatusPanel/UnitStatusFrame0/HeroSelectedTalentTreeFrame";
    if r64(img(screen::INTERFACE)) == 0 { return Vec::new() }
    let mut all = Vec::new();
    for table in TABLES {
        let Some(table) = screen::frames(&format!("{UPPER}/{table}")).into_iter().find(|f| screen::seen(*f)) else { continue };
        for row in screen::below(table, "PlayerFrame").into_iter().flat_map(|f| screen::frames_from(f, ROW)) {
            if !screen::seen(row) { continue }
            let player = match (r8(row + 0x130), r32(row + 0x134)) {
                (NOBODY, 2) => continue,
                (NOBODY, team) => call(Place::Rva(PLAYER_OF_A_TEAM), &[team as u64, r32(row + 0x138) as u64]) as u8,
                (player, _) => player,
            };
            for k in 0..r32(row + 0x140) as u64 {
                let cell = r64(r64(row + 0x150) + 8 * k);
                if screen::seen(cell) { all.push(Cell { player, index: r32(cell + 0x154), place: screen::place(cell) }) }
            }
        }
    }
    all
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
