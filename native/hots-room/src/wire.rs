//! What goes over the wire. Only named actions of the match, never lines of text for the engine, paths or files.
use serde::{Deserialize, Serialize};

/// What a client says it speaks. 1: a room on one of the game's maps. 2: one on a map of somebody's own (27.12.2026): `Door::MakeOwn`, the land,
/// the actions of `is_of_own_maps`. All of 2 was written behind what 1 had, so a server of 2 serves both, and a client asks for 2 only when it
/// needs it: an older server still opens the other rooms.
pub const PROTOCOL: u32 = 1;
pub const OWN_MAPS: u32 = 2;
/// A map of one's own, packed (Project::packed of hots-map-project): the server keeps it, it does not read it.
pub const LONGEST_LAND: u32 = 6 << 20;
pub const LAND_PART: usize = 200_000;
/// Loops of the match a second.
pub const LOOPS: u32 = 16;
/// The places of players in a match.
pub const SLOTS: u8 = 10;
/// The longest message of a stream, and the longest action of a player.
pub const LONGEST_MESSAGE: usize = 1 << 20;
pub const LONGEST_ACTION: usize = 700;

/// A place of the map in the engine's own unit, 1/4096: every client gets the very same number.
pub type Fixed = i32;
pub fn fixed(x: f32) -> Fixed {
    (f64::from(x) * 4096.0).round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}
pub fn real(x: Fixed) -> f32 {
    x as f32 / 4096.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Aim {
    None,
    Place([Fixed; 3]),
    Drawn([Fixed; 3], [Fixed; 3]),
    Unit(u32),
    /// Without the heights: where the engine has met no ground there.
    Flat([Fixed; 2]),
    FlatDrawn([Fixed; 2], [Fixed; 2]),
}
/// What can be done in a match. The target is final: who gave the order has looked where his pointer was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    // the hero of a place
    Order { units: Vec<u32>, ability: String, index: u8, aim: Aim, queued: bool },
    Held { at: Option<[Fixed; 3]> },
    Jump { unit: u32 },
    Run { unit: u32, on: bool },
    Talent { tier: u8, column: u8, on: bool },
    // the world, for who leads the room
    Hero { player: u8, hero: String, at: [Fixed; 2], level: u8, talents: Vec<(u8, u8)> },
    Look { player: u8, skin: String, mount: String },
    Unit { kind: String, player: u8, at: [Fixed; 2] },
    Remove { unit: u32 },
    Clear,
    Move { unit: u32, at: [Fixed; 2], facing: Fixed },
    Owner { unit: u32, player: u8 },
    Vitals { unit: u32, life: Fixed, energy: Fixed },
    Level { player: u8, level: u8 },
    TalentOf { player: u8, tier: u8, column: u8, on: bool },
    Stacks { player: u8, quest: String, count: i32 },
    Ai { player: u8, on: bool, difficulty: u8 },
    Refresh { player: u8 },
    Waves { on: bool },
    Seed { seed: u32 },
    /// A placement in the place of all that stands: heroes and units, in the order they were written down.
    Arrange(Vec<Action>),
    // what a map of one's own needs besides
    /// The map's own units go there, fighting on the way or not.
    Send { units: Vec<u32>, attack: bool, to: [Fixed; 2] },
    Lead { units: Vec<u32>, to: [Fixed; 2] },
    Unhook { unit: u32 },
    Decor { id: u32, kind: String, variation: u16, at: [Fixed; 2], facing: Fixed, scale: Fixed, height: Fixed },
    Undecor { id: u32 },
    Light { light: String },
    Camp { number: u8, kinds: [u8; 2], at: [Fixed; 2], facing: Fixed, first: Fixed, again: Fixed, capture: Fixed, radius: Fixed, leash: Fixed, flag: [Fixed; 2], posts: Vec<[Fixed; 2]> },
    /// A rule of the map has come to pass: everybody sees what it says. The match itself does not change by it.
    Happens { rule: u32 },
    /// The map's own script is asked to do something (`TankField_...`).
    Asks { what: String, with: Vec<Word> },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Word {
    Whole(i32),
    Part(Fixed),
    Name(String),
    Unit(u32),
}
impl Action {
    /// Only a server that knows maps of one's own can read it.
    pub fn is_of_own_maps(&self) -> bool {
        matches!(self, Self::Send { .. } | Self::Lead { .. } | Self::Unhook { .. } | Self::Decor { .. } | Self::Undecor { .. } | Self::Light { .. } | Self::Camp { .. } | Self::Happens { .. } | Self::Asks { .. })
    }
    /// A player may do it with the hero of his own place; the rest is for who leads the room.
    pub fn is_of_a_player(&self) -> bool {
        matches!(self, Self::Order { .. } | Self::Held { .. } | Self::Jump { .. } | Self::Run { .. } | Self::Talent { .. })
    }
    /// Whose hero is made or dressed: a player may do that too, for his own place, when the coach lets him.
    pub fn chooses_for(&self) -> Option<u8> {
        match self {
            Self::Hero { player, .. } | Self::Look { player, .. } => Some(*player),
            _ => None,
        }
    }
    /// A player's own affair though it is a change of the world: his hero, when that is free, and that the game's AI does not lead it any more.
    pub fn is_his_own(&self, slot: u8, choice: bool) -> bool {
        slot != 0 && (matches!(self, Self::Ai { player, on: false, .. } if *player == slot) || choice && self.chooses_for() == Some(slot))
    }
    /// It can be done while the match stands.
    pub fn is_for_a_pause(&self) -> bool {
        !self.is_of_a_player() || matches!(self, Self::Talent { .. })
    }
    /// The bounds that can be known without the world.
    pub fn is_sound(&self) -> bool {
        const FAR: Fixed = 1024 * 4096;
        let near = |at: &[Fixed]| at.iter().all(|x| (-FAR..=FAR).contains(x));
        // names of the game's data: letters, digits and few signs
        let name = |s: &str, may_be_empty: bool| s.len() <= 80 && (may_be_empty || !s.is_empty()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "_,-.@".contains(c));
        let player = |p: &u8| (1..=SLOTS).contains(p);
        let talent = |tier: &u8, column: &u8| (1..=7).contains(tier) && (1..=8).contains(column);
        match self {
            Self::Order { units, ability, aim, .. } => {
                (1..=32).contains(&units.len())
                    && name(ability, true)
                    && match aim {
                        Aim::Place(at) => near(at),
                        Aim::Drawn(a, b) => near(a) && near(b),
                        Aim::Flat(at) => near(at),
                        Aim::FlatDrawn(a, b) => near(a) && near(b),
                        Aim::None | Aim::Unit(_) => true,
                    }
            }
            Self::Held { at } => at.is_none_or(|at| near(&at)),
            Self::Jump { .. } | Self::Run { .. } | Self::Remove { .. } | Self::Clear | Self::Waves { .. } | Self::Seed { .. } => true,
            // only what a placement is written with (play/tactics.rs, arena)
            Self::Arrange(all) => all.len() <= 4000 && all.iter().all(|a| matches!(a, Self::Hero { .. } | Self::Look { .. } | Self::Unit { .. } | Self::Move { .. } | Self::Vitals { .. } | Self::Stacks { .. }) && a.is_sound()),
            Self::Talent { tier, column, .. } => talent(tier, column),
            Self::TalentOf { player: p, tier, column, .. } => player(p) && talent(tier, column),
            Self::Hero { player: p, hero, at, level, talents } => player(p) && name(hero, false) && near(at) && (1..=30).contains(level) && talents.len() <= 7 && talents.iter().all(|(t, c)| talent(t, c)),
            Self::Look { player: p, skin, mount } => player(p) && name(skin, true) && name(mount, true),
            Self::Unit { kind, player, at } => name(kind, false) && *player <= 15 && near(at),
            Self::Move { at, facing, .. } => near(at) && near(&[*facing]),
            Self::Owner { player, .. } => *player <= 15,
            Self::Vitals { life, energy, .. } => *life >= 0 && *energy >= 0,
            Self::Level { player: p, level } => player(p) && (1..=30).contains(level),
            Self::Stacks { player: p, quest, .. } => player(p) && name(quest, true),
            Self::Ai { player: p, difficulty, .. } => player(p) && (1..=15).contains(difficulty),
            Self::Refresh { player: p } => player(p),
            Self::Send { units, to, .. } | Self::Lead { units, to } => (1..=120).contains(&units.len()) && near(to),
            Self::Unhook { .. } | Self::Undecor { .. } | Self::Happens { .. } => true,
            Self::Asks { what, with } => what.starts_with("TankField_") && name(what, false) && with.len() <= 16 && with.iter().all(|word| if let Word::Name(text) = word { name(text, true) } else { true }),
            Self::Decor { kind, at, facing, scale, height, .. } => name(kind.strip_prefix("figure:").unwrap_or(kind), true) && near(at) && near(&[*facing, *height]) && (0..=100 * 4096).contains(scale),
            Self::Light { light } => name(light, true),
            Self::Camp { at, facing, first, again, capture, radius, leash, flag, posts, .. } => {
                near(at) && near(flag) && near(&[*facing, *radius, *leash]) && [first, again, capture].iter().all(|x| **x >= 0) && posts.len() <= 16 && posts.iter().all(|at| near(at))
            }
        }
    }
}

/// An action in its frame. `slot`: the place it is done from, 0 for the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub slot: u8,
    pub action: Action,
}
/// All that is done at the beginning of a loop, in this order. An empty one lets the loop go by; a missing one halts the match.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// Counted from the exercise's first loop.
    pub at: u32,
    pub done: Vec<Done>,
}

pub type MemberId = u16;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// The coach leads the heroes, the others look on.
    Show,
    /// One place on each side, both have to be there.
    Duel,
    /// Up to ten players.
    Group,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// The match goes on.
    Going,
    /// It stands at an agreed loop.
    Paused,
}
/// Why the match stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Why {
    Coach,
    /// Somebody who plays is gone or far behind.
    Waiting(String),
    /// Two clients have not got the same match at this loop.
    Apart(u32),
    /// The round has become too long to be kept: the exercise has to begin anew.
    Long,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: MemberId,
    pub name: String,
    pub coach: bool,
    /// The place he plays, 0: he looks on.
    pub slot: u8,
    pub here: bool,
    /// The loop his client has reached.
    pub at: u32,
}
/// What a match begins with: the same on every computer, else they do not play together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// The game's version.
    pub build: u32,
    /// The map by its name in the client's list, never a path.
    pub map: String,
    /// The sum over the map as it is opened, and the seed.
    pub map_sum: u32,
    pub seed: u32,
    /// The engine's own loop at which the exercise's loop 0 lies.
    pub first: u32,
}
/// What has been done in a sandbox before it became a room, by the loops; frames without anything are left out. It was all done by the one who opens
/// it: an order may have the place 0 here, it is not asked again whose units these are.
pub type Before = Vec<(u32, Done)>;
impl Done {
    pub fn is_of_before(&self) -> bool {
        self.slot <= SLOTS
            && self.action.is_sound()
            && match self.action {
                Action::Held { .. } | Action::Talent { .. } => self.slot != 0,
                Action::Order { .. } | Action::Jump { .. } | Action::Run { .. } => true,
                _ => self.slot == 0,
            }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub code: String,
    pub mode: Mode,
    pub start: Start,
    /// Begins anew with every reset of the exercise; what belongs to another one is thrown away.
    pub epoch: u32,
    pub stage: Stage,
    pub why: Option<Why>,
    /// The loop the exercise begins at after its preparation, when the coach has marked it.
    pub mark: Option<u32>,
    /// A player may take another hero for his own place.
    pub choice: bool,
    pub members: Vec<Member>,
}

/// From a client, over its stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ask {
    Hello { protocol: u32, engine: u64, name: String, door: Door },
    /// The coach gives a place to a member (0: none), or a member asks for a free one.
    Slot { member: MemberId, slot: u8 },
    Mode(Mode),
    Pause(bool),
    /// From here on the exercise; a reset goes back to this loop.
    Mark,
    Reset,
    Choice(bool),
    /// After `Door::Make` with loops behind it: what was done in them, one part after the other.
    Before { done: Before, last: bool },
    /// A change of the world that is too long for a datagram.
    World(Action),
    /// The frames from this loop on have not come.
    Missing { epoch: u32, from: u32 },
    /// The state after a loop, and thereby how far the client is.
    State { epoch: u32, at: u32, sum: u64 },
    Kick(MemberId),
    /// The code of the invitation is made anew: the old one opens nothing.
    NewCode,
    /// All marks on the ground the coach shows, in the place of the ones before.
    Board(Board),
    Leave,
    /// After `Door::MakeOwn`: the map, one part after the other.
    Land { part: Vec<u8>, last: bool },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Door {
    /// `pass`: what the server's owner has given to those who may open rooms on it; empty where he asks for none.
    /// `loops`: so many the sandbox has behind it already; the room begins when `Ask::Before` has told what was done in them.
    Make { mode: Mode, start: Start, pass: String, loops: u32 },
    Join { code: String },
    /// Back after the connection was lost.
    /// `from`: the first frame of this round he has not got.
    Back { code: String, key: [u8; 16], epoch: u32, from: u32 },
    /// The same as `Make` on a map of one's own, of so many bytes. The room stands until its coach lets it go, and its exercise begins where the
    /// sandbox stood.
    MakeOwn { mode: Mode, start: Start, pass: String, loops: u32, land: u32 },
}
/// From the server, over the client's stream.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tell {
    Welcome { you: MemberId, key: [u8; 16] },
    Room(Room),
    /// Frames one after the other: the match up to now for who comes later, those that were lost.
    Frames { epoch: u32, frames: Vec<Frame> },
    Board(Board),
    /// The server has not taken something, or lets nobody in.
    No(No),
    /// Before `Room`: the match is on a map of the coach's own, of so many bytes; it comes in the messages after this one.
    LandComes(u32),
    Land { part: Vec<u8>, last: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum No {
    OtherProtocol,
    OtherEngine,
    NoSuchRoom,
    Full,
    NotAllowed,
    SlotTaken,
    /// The receiver's match is not the coach's any more: he has to go through it again.
    Apart,
    TooMuch,
    /// The coach has sent him out.
    Closed,
    /// The coach has gone, and the room with him.
    Over,
}
/// An arrow from a place of the map to another one, or a zone: its middle and a place of its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub zone: bool,
    pub colour: u8,
    pub from: [Fixed; 2],
    pub to: [Fixed; 2],
}
pub type Board = Vec<Mark>;
/// So many marks at most.
pub const BOARD: usize = 300;
/// Where a member looks and points: only the last one counts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub at: [Fixed; 2],
    pub yaw: Fixed,
    pub pitch: Fixed,
    pub distance: Fixed,
    pub fov: Fixed,
    /// The ground under his pointer.
    pub pointer: Option<[Fixed; 3]>,
}

/// Datagrams: what is late is worth nothing, what is lost comes again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Up {
    /// All actions the server has not said it has, the oldest first; the first one's number, counted from the connection's and the epoch's beginning.
    Actions { epoch: u32, first: u32, actions: Vec<Done> },
    Look(Look),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Down {
    /// The newest frame and as many before it as there is room for, one after the other; how many actions of the receiver have come.
    Frames { epoch: u32, taken: u32, frames: Vec<Frame> },
    /// No new frame (a pause): how many actions have come, and how many frames there are, so that a lost last one is missed.
    Taken { epoch: u32, taken: u32, frames: u32 },
    Look { of: MemberId, look: Look },
}

pub fn write<T: Serialize>(what: &T) -> Vec<u8> {
    postcard::to_stdvec(what).expect("written to memory")
}
pub fn read<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Option<T> {
    match postcard::take_from_bytes(bytes) {
        Ok((what, [])) => Some(what),
        _ => None,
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
